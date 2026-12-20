//! Auto-reconnecting WebSocket client that syncs incoming [`ServerEvent`]s into SQLite before forwarding to Dart.

use std::sync::Arc;
use std::time::Duration;

use contexta_common::{ClientEvent, ConnectionState, ContextaError, ServerEvent};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::AUTHORIZATION;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use url::Url;

use crate::db::LocalDb;
use crate::frb_generated::StreamSink;
use crate::http::ApiClient;
use crate::runtime::ClientContext;

/// Exponential backoff configuration for WebSocket reconnections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackoffConfig {
    pub initial: Duration,
    pub max: Duration,
}

impl Default for BackoffConfig {
    fn default() -> Self {
        Self {
            initial: Duration::from_secs(1),
            max: Duration::from_secs(30),
        }
    }
}

impl BackoffConfig {
    /// Computes the reconnect delay for a zero-based retry `attempt` (`1s -> 2s -> 4s -> ... -> max`).
    pub fn delay_for(&self, attempt: u32) -> Duration {
        let exp = attempt.min(16);
        let factor = 1u32.checked_shl(exp).unwrap_or(u32::MAX);
        self.initial.saturating_mul(factor).min(self.max)
    }
}

/// Computes the default exponential reconnect backoff (`1s -> 2s -> 4s -> 8s -> 16s -> 30s`).
pub fn compute_backoff(attempt: u32) -> Duration {
    BackoffConfig::default().delay_for(attempt)
}

/// Converts an HTTP(S) base server URL to its `ws(s)://.../ws` WebSocket endpoint URL.
pub fn build_ws_url(base_url: &Url) -> Result<Url, ContextaError> {
    let ws_scheme = match base_url.scheme() {
        "http" => "ws",
        "https" => "wss",
        other => {
            return Err(ContextaError::Validation(format!(
                "unsupported scheme for WebSocket: {other}"
            )));
        }
    };

    let mut url = base_url.clone();
    url.set_scheme(ws_scheme)
        .map_err(|_| ContextaError::Validation("failed to set WebSocket scheme".to_owned()))?;
    let path = url.path().trim_end_matches('/');
    url.set_path(&format!("{path}/ws"));
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}

/// Abstraction over event delivery sinks so [`run_ws_loop`] can target FRB `StreamSink` in
/// production and an in-memory collector in tests.
pub trait EventSink: Send + Sync {
    fn emit(&self, event: ServerEvent) -> Result<(), String>;
}

/// Production [`EventSink`] backed by Flutter Rust Bridge's `StreamSink`.
pub struct FrbEventSink(pub StreamSink<ServerEvent>);

impl EventSink for FrbEventSink {
    fn emit(&self, event: ServerEvent) -> Result<(), String> {
        self.0.add(event).map_err(|err| err.to_string())
    }
}

/// Applies an incoming [`ServerEvent`] to the local SQLite cache so local state is always up to date
/// before notifying the UI layer.
pub async fn apply_event_to_cache(db: &LocalDb, event: &ServerEvent) {
    let result = match event {
        ServerEvent::ChatCreated { chat } => db.upsert_chat(chat.clone()).await,
        ServerEvent::MessageReceived { message } | ServerEvent::MessageUpdated { message } => {
            db.upsert_message(message.clone()).await
        }
        ServerEvent::MessageDeleted { message_id, .. } => db.delete_message(*message_id).await,
        ServerEvent::DeliveryStatusUpdated {
            message_id, status, ..
        } => {
            db.update_message_delivery_status(*message_id, *status)
                .await
        }
        ServerEvent::ThreadUpdated { thread } => db.upsert_thread(thread.clone()).await,
        ServerEvent::MemoryExtracted { memory } | ServerEvent::MemoryUpdated { memory } => {
            db.upsert_memory(memory.clone()).await
        }
        ServerEvent::ConnectionStateChanged { .. }
        | ServerEvent::TypingChanged { .. }
        | ServerEvent::PresenceChanged { .. }
        | ServerEvent::FraudAlertRaised { .. }
        | ServerEvent::TwinDraftSuggested { .. }
        | ServerEvent::TwinNeedsOwner { .. }
        | ServerEvent::TranscriptionFailed { .. } => Ok(()),
    };

    if let Err(err) = result {
        tracing::warn!(error = %err, "failed to sync incoming ServerEvent into SQLite cache");
    }
}

fn emit_state(
    sink: &dyn EventSink,
    last_state: &mut Option<ConnectionState>,
    state: ConnectionState,
) -> bool {
    if *last_state == Some(state) {
        return true;
    }
    *last_state = Some(state);
    sink.emit(ServerEvent::ConnectionStateChanged { state })
        .is_ok()
}

/// Runs the auto-reconnecting WebSocket loop until `cancel` is triggered or `sink` closes.
pub async fn run_ws_loop(
    ctx: Arc<ClientContext>,
    sink: Arc<dyn EventSink>,
    mut cancel: watch::Receiver<bool>,
    backoff: BackoffConfig,
) {
    let ws_url = match build_ws_url(&ctx.base_url) {
        Ok(url) => url,
        Err(err) => {
            tracing::error!(error = %err, "invalid WebSocket URL");
            let _ = sink.emit(ServerEvent::ConnectionStateChanged {
                state: ConnectionState::Disconnected,
            });
            return;
        }
    };

    let mut attempt: u32 = 0;
    let mut last_state: Option<ConnectionState> = None;

    loop {
        if *cancel.borrow() {
            let _ = emit_state(&*sink, &mut last_state, ConnectionState::Disconnected);
            break;
        }

        let initial_state = if attempt == 0 {
            ConnectionState::Connecting
        } else {
            ConnectionState::Reconnecting
        };
        if !emit_state(&*sink, &mut last_state, initial_state) {
            break;
        }

        let mut request = match ws_url.as_str().into_client_request() {
            Ok(req) => req,
            Err(err) => {
                tracing::error!(error = %err, "failed to construct WebSocket request");
                let _ = emit_state(&*sink, &mut last_state, ConnectionState::Disconnected);
                break;
            }
        };

        if let Some(token) = ctx.auth_token().await {
            if let Ok(header_val) = format!("Bearer {token}").parse() {
                request.headers_mut().insert(AUTHORIZATION, header_val);
            }
        }

        let connect_result = tokio::select! {
            _ = cancel.changed() => {
                let _ = emit_state(&*sink, &mut last_state, ConnectionState::Disconnected);
                break;
            }
            res = tokio_tungstenite::connect_async(request) => res,
        };

        match connect_result {
            Ok((ws_stream, _)) => {
                attempt = 0;
                if !emit_state(&*sink, &mut last_state, ConnectionState::Connected) {
                    break;
                }

                let (mut ws_tx, mut ws_rx) = ws_stream.split();
                let (out_tx, mut out_rx) = mpsc::channel::<ClientEvent>(64);
                ctx.set_ws_outbound(Some(out_tx)).await;
                let mut sink_closed = false;

                loop {
                    tokio::select! {
                        _ = cancel.changed() => {
                            ctx.set_ws_outbound(None).await;
                            let _ = ws_tx.send(WsMessage::Close(None)).await;
                            let _ = emit_state(&*sink, &mut last_state, ConnectionState::Disconnected);
                            return;
                        }
                        outbound = out_rx.recv() => {
                            if let Some(client_event) = outbound {
                                if let Ok(json) = serde_json::to_string(&client_event) {
                                    if ws_tx.send(WsMessage::Text(json.into())).await.is_err() {
                                        break;
                                    }
                                }
                            }
                        }
                        frame = ws_rx.next() => {
                            match frame {
                                Some(Ok(WsMessage::Text(text))) => {
                                    match serde_json::from_str::<ServerEvent>(text.as_str()) {
                                        Ok(ServerEvent::ConnectionStateChanged { state }) => {
                                            if !emit_state(&*sink, &mut last_state, state) {
                                                sink_closed = true;
                                                break;
                                            }
                                        }
                                        Ok(event) => {
                                            if let ServerEvent::MessageReceived { ref message } = event {
                                                let has_chat = ctx.db.has_chat(message.chat_id).await.unwrap_or(true);
                                                if !has_chat {
                                                    if let Ok(chats) = ApiClient::new(Arc::clone(&ctx)).get_chats().await {
                                                        let _ = ctx.db.upsert_chats(chats.clone()).await;
                                                        if let Some(new_chat) = chats.into_iter().find(|c| c.id == message.chat_id) {
                                                            if sink.emit(ServerEvent::ChatCreated { chat: new_chat }).is_err() {
                                                                sink_closed = true;
                                                                break;
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            apply_event_to_cache(&ctx.db, &event).await;
                                            if sink.emit(event).is_err() {
                                                sink_closed = true;
                                                break;
                                            }
                                        }
                                        Err(err) => {
                                            tracing::warn!(error = %err, "ignoring unrecognized WebSocket JSON frame");
                                        }
                                    }
                                }
                                Some(Ok(WsMessage::Ping(payload))) => {
                                    if ws_tx.send(WsMessage::Pong(payload)).await.is_err() {
                                        break;
                                    }
                                }
                                Some(Ok(WsMessage::Pong(_))) | Some(Ok(WsMessage::Binary(_))) | Some(Ok(WsMessage::Frame(_))) => {}
                                Some(Ok(WsMessage::Close(_))) | None => break,
                                Some(Err(err)) => {
                                    tracing::debug!(error = %err, "WebSocket stream error");
                                    break;
                                }
                            }
                        }
                    }
                }

                ctx.set_ws_outbound(None).await;

                if sink_closed {
                    let _ = ws_tx.send(WsMessage::Close(None)).await;
                    break;
                }
            }
            Err(err) => {
                tracing::debug!(error = %err, attempt, "WebSocket connection failed");
            }
        }

        if *cancel.borrow() {
            let _ = emit_state(&*sink, &mut last_state, ConnectionState::Disconnected);
            break;
        }

        if !emit_state(&*sink, &mut last_state, ConnectionState::Reconnecting) {
            break;
        }

        let delay = backoff.delay_for(attempt);
        attempt = attempt.saturating_add(1);

        tokio::select! {
            _ = cancel.changed() => {
                let _ = emit_state(&*sink, &mut last_state, ConnectionState::Disconnected);
                break;
            }
            _ = tokio::time::sleep(delay) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    use axum::extract::ws::{Message as AxumWsMessage, WebSocket, WebSocketUpgrade};
    use axum::http::{HeaderMap, StatusCode};
    use axum::response::IntoResponse;
    use axum::routing::get;
    use axum::{Json, Router};
    use chrono::Utc;
    use contexta_common::{
        ChatKind, ChatSummary, DeliveryStatus, MemoryItemDto, MemoryKind, MessageDto, MessageKind,
        ThreadDto,
    };
    use tokio::net::TcpListener;
    use tokio::sync::Notify;
    use uuid::Uuid;

    use super::*;

    struct MockEventSink {
        events: Mutex<Vec<ServerEvent>>,
        notify: Notify,
    }

    impl MockEventSink {
        fn new() -> Self {
            Self {
                events: Mutex::new(Vec::new()),
                notify: Notify::new(),
            }
        }

        fn snapshot(&self) -> Vec<ServerEvent> {
            self.events.lock().unwrap().clone()
        }
    }

    impl EventSink for MockEventSink {
        fn emit(&self, event: ServerEvent) -> Result<(), String> {
            self.events.lock().unwrap().push(event);
            self.notify.notify_waiters();
            Ok(())
        }
    }

    #[test]
    fn compute_backoff_scales_exponentially_and_caps_at_30s() {
        assert_eq!(compute_backoff(0), Duration::from_secs(1));
        assert_eq!(compute_backoff(1), Duration::from_secs(2));
        assert_eq!(compute_backoff(2), Duration::from_secs(4));
        assert_eq!(compute_backoff(3), Duration::from_secs(8));
        assert_eq!(compute_backoff(4), Duration::from_secs(16));
        assert_eq!(compute_backoff(5), Duration::from_secs(30));
        assert_eq!(compute_backoff(100), Duration::from_secs(30));
    }

    #[test]
    fn build_ws_url_converts_http_and_https_schemes() {
        let http = Url::parse("http://127.0.0.1:3000").unwrap();
        assert_eq!(
            build_ws_url(&http).unwrap().as_str(),
            "ws://127.0.0.1:3000/ws"
        );

        let http_default_port = Url::parse("http://contexta.local").unwrap();
        let ws_default = build_ws_url(&http_default_port).unwrap();
        assert_eq!(ws_default.as_str(), "ws://contexta.local/ws");
        assert_eq!(ws_default.port(), None);

        let tailscale_https = Url::parse("https://contexta.example.ts.net").unwrap();
        let tailscale_wss = build_ws_url(&tailscale_https).unwrap();
        assert_eq!(tailscale_wss.as_str(), "wss://contexta.example.ts.net/ws");
        assert_eq!(tailscale_wss.port(), None);

        let tailscale_trailing = Url::parse("https://contexta.example.ts.net/").unwrap();
        assert_eq!(
            build_ws_url(&tailscale_trailing).unwrap().as_str(),
            "wss://contexta.example.ts.net/ws"
        );

        let https = Url::parse("https://api.contexta.app/v1/").unwrap();
        assert_eq!(
            build_ws_url(&https).unwrap().as_str(),
            "wss://api.contexta.app/v1/ws"
        );
    }

    #[tokio::test]
    async fn ws_client_receives_events_syncs_sqlite_and_reconnects_after_drop() {
        let chat_id = Uuid::new_v4();
        let msg_id = Uuid::new_v4();
        let thread_id = Uuid::new_v4();
        let memory_id = Uuid::new_v4();
        let conn_counter = Arc::new(AtomicUsize::new(0));
        let pong_received = Arc::new(AtomicUsize::new(0));

        let msg_v1 = MessageDto {
            id: msg_id,
            chat_id,
            sender_id: Uuid::new_v4(),
            thread_id: Some(thread_id),
            reply_to_id: None,
            kind: MessageKind::Text,
            text: Some("Initial WS message".to_owned()),
            transcript: None,
            sent_by_twin: false,
            delivery_status: DeliveryStatus::Sent,
            attachment: None,
            created_at: Utc::now(),
            edited_at: None,
        };
        let mut msg_v2 = msg_v1.clone();
        msg_v2.text = Some("Edited WS message".to_owned());

        let thread = ThreadDto {
            id: thread_id,
            chat_id,
            title: "Realtime Thread".to_owned(),
            summary: Some("Synced over WS".to_owned()),
            color_idx: 3,
            message_count: 1,
            last_message_at: Some(Utc::now()),
        };

        let memory_v1 = MemoryItemDto {
            id: memory_id,
            chat_id,
            source_message_id: Some(msg_id),
            kind: MemoryKind::Task,
            content: "Auto-sync memory".to_owned(),
            visibility: contexta_common::MemoryVisibility::ChatOnly,
            is_done: false,
            due_at: None,
            created_at: Utc::now(),
        };
        let mut memory_v2 = memory_v1.clone();
        memory_v2.is_done = true;

        let counter_clone = Arc::clone(&conn_counter);
        let pong_clone = Arc::clone(&pong_received);

        let app = Router::new().route(
            "/ws",
            get(move |headers: HeaderMap, ws: WebSocketUpgrade| {
                let c = Arc::clone(&counter_clone);
                let p = Arc::clone(&pong_clone);
                let m1 = msg_v1.clone();
                let m2 = msg_v2.clone();
                let th = thread.clone();
                let mem1 = memory_v1.clone();
                let mem2 = memory_v2.clone();
                async move {
                    let auth = headers
                        .get(axum::http::header::AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default();
                    if auth != "Bearer ws-test-jwt" {
                        return StatusCode::UNAUTHORIZED.into_response();
                    }
                    let attempt_num = c.fetch_add(1, Ordering::SeqCst);
                    ws.on_upgrade(move |mut socket: WebSocket| async move {
                        if attempt_num == 0 {
                            let _ = socket
                                .send(AxumWsMessage::Ping(b"ping".to_vec().into()))
                                .await;
                            if let Some(Ok(AxumWsMessage::Pong(_))) = socket.recv().await {
                                p.fetch_add(1, Ordering::SeqCst);
                            }
                            for ev in [
                                ServerEvent::MessageReceived { message: m1 },
                                ServerEvent::ThreadUpdated { thread: th },
                                ServerEvent::MemoryExtracted { memory: mem1 },
                            ] {
                                let json = serde_json::to_string(&ev).unwrap();
                                let _ = socket.send(AxumWsMessage::Text(json.into())).await;
                            }
                            // Force drop to trigger auto-reconnect
                            let _ = socket.send(AxumWsMessage::Close(None)).await;
                        } else {
                            for ev in [
                                ServerEvent::MessageUpdated { message: m2 },
                                ServerEvent::MemoryUpdated { memory: mem2 },
                            ] {
                                let json = serde_json::to_string(&ev).unwrap();
                                let _ = socket.send(AxumWsMessage::Text(json.into())).await;
                            }
                            // Hold open until client cancels
                            while let Some(Ok(_)) = socket.recv().await {}
                        }
                    })
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let ctx = Arc::new(
            ClientContext::new(
                &format!("http://{addr}"),
                ":memory:",
                Some("ws-test-jwt".to_owned()),
            )
            .await
            .unwrap(),
        );
        let sink = Arc::new(MockEventSink::new());
        let cancel_rx = ctx.reset_ws_cancellation().await;

        let ws_task = tokio::spawn(run_ws_loop(
            Arc::clone(&ctx),
            sink.clone(),
            cancel_rx,
            BackoffConfig {
                initial: Duration::from_millis(20),
                max: Duration::from_millis(100),
            },
        ));

        // Wait until the post-reconnect MemoryUpdated event arrives
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let events = sink.snapshot();
                if events
                    .iter()
                    .any(|e| matches!(e, ServerEvent::MemoryUpdated { .. }))
                {
                    break;
                }
                sink.notify.notified().await;
            }
        })
        .await
        .expect("timed out waiting for WS reconnect + events");

        // Cancel WS loop cleanly
        ctx.cancel_ws().await;
        ws_task.await.expect("ws task finished");
        server.abort();

        // Verify ping/pong and reconnect occurred
        assert_eq!(pong_received.load(Ordering::SeqCst), 1);
        assert!(conn_counter.load(Ordering::SeqCst) >= 2);

        // Verify state transitions observed by Dart sink
        let events = sink.snapshot();
        assert!(events.contains(&ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Connecting,
        }));
        assert!(events.contains(&ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Connected,
        }));
        assert!(events.contains(&ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Reconnecting,
        }));
        assert!(events.contains(&ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Disconnected,
        }));

        // Verify SQLite cache was synced by incoming WS events
        let cached_msgs = ctx.db.list_messages(chat_id, None, None, 10).await.unwrap();
        assert_eq!(cached_msgs.len(), 1);
        assert_eq!(cached_msgs[0].text.as_deref(), Some("Edited WS message"));

        let cached_threads = ctx.db.list_threads(chat_id).await.unwrap();
        assert_eq!(cached_threads.len(), 1);
        assert_eq!(cached_threads[0].title, "Realtime Thread");

        let cached_memories = ctx.db.list_memories(chat_id).await.unwrap();
        assert_eq!(cached_memories.len(), 1);
        assert!(cached_memories[0].is_done);
    }

    #[tokio::test]
    async fn ws_client_caches_chat_created_and_fetches_unknown_chat_on_message_received() {
        let created_chat_id = Uuid::new_v4();
        let unknown_chat_id = Uuid::new_v4();

        let direct_chat = ChatSummary {
            id: created_chat_id,
            kind: ChatKind::Direct,
            title: "Alice".to_owned(),
            avatar_url: None,
            last_message_preview: None,
            last_message_at: None,
            unread_count: 0,
            twin_enabled: false,
            is_muted: false,
            is_archived: false,
            is_online: false,
            last_seen_at: None,
            needs_owner_reason: None,
            needs_owner_message_id: None,
            is_blocked: false,
        };
        let discovered_chat = ChatSummary {
            id: unknown_chat_id,
            kind: ChatKind::Direct,
            title: "Bob".to_owned(),
            avatar_url: None,
            last_message_preview: Some("Hey there!".to_owned()),
            last_message_at: Some(Utc::now()),
            unread_count: 1,
            twin_enabled: false,
            is_muted: false,
            is_archived: false,
            is_online: false,
            last_seen_at: None,
            needs_owner_reason: None,
            needs_owner_message_id: None,
            is_blocked: false,
        };
        let msg_for_unknown = MessageDto {
            id: Uuid::new_v4(),
            chat_id: unknown_chat_id,
            sender_id: Uuid::new_v4(),
            thread_id: None,
            reply_to_id: None,
            kind: MessageKind::Text,
            text: Some("Hey there!".to_owned()),
            transcript: None,
            sent_by_twin: false,
            delivery_status: DeliveryStatus::Sent,
            attachment: None,
            created_at: Utc::now(),
            edited_at: None,
        };

        let chat_list_resp = vec![direct_chat.clone(), discovered_chat.clone()];
        let app = Router::new()
            .route(
                "/api/v1/chats",
                get(move || {
                    let list = chat_list_resp.clone();
                    async move { Json(list) }
                }),
            )
            .route(
                "/ws",
                get(move |ws: WebSocketUpgrade| {
                    let c1 = direct_chat.clone();
                    let m1 = msg_for_unknown.clone();
                    async move {
                        ws.on_upgrade(move |mut socket: WebSocket| async move {
                            for ev in [
                                ServerEvent::ChatCreated { chat: c1 },
                                ServerEvent::MessageReceived { message: m1 },
                            ] {
                                let json = serde_json::to_string(&ev).unwrap();
                                let _ = socket.send(AxumWsMessage::Text(json.into())).await;
                            }
                            while let Some(Ok(_)) = socket.recv().await {}
                        })
                    }
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let ctx = Arc::new(
            ClientContext::new(
                &format!("http://{addr}"),
                ":memory:",
                Some("ws-test-jwt".to_owned()),
            )
            .await
            .unwrap(),
        );
        let sink = Arc::new(MockEventSink::new());
        let cancel_rx = ctx.reset_ws_cancellation().await;

        let ws_task = tokio::spawn(run_ws_loop(
            Arc::clone(&ctx),
            sink.clone(),
            cancel_rx,
            BackoffConfig {
                initial: Duration::from_millis(20),
                max: Duration::from_millis(100),
            },
        ));

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let events = sink.snapshot();
                if events
                    .iter()
                    .any(|e| matches!(e, ServerEvent::MessageReceived { .. }))
                {
                    break;
                }
                sink.notify.notified().await;
            }
        })
        .await
        .expect("timed out waiting for ChatCreated + MessageReceived");

        ctx.cancel_ws().await;
        ws_task.await.expect("ws task finished");
        server.abort();

        assert!(ctx.db.has_chat(created_chat_id).await.unwrap());
        assert!(ctx.db.has_chat(unknown_chat_id).await.unwrap());

        let events = sink.snapshot();
        let created_ids: Vec<Uuid> = events
            .iter()
            .filter_map(|e| match e {
                ServerEvent::ChatCreated { chat } => Some(chat.id),
                _ => None,
            })
            .collect();
        assert!(created_ids.contains(&created_chat_id));
        assert!(created_ids.contains(&unknown_chat_id));
    }

    #[tokio::test]
    async fn ws_client_sends_typing_and_forwards_presence_typing_and_twin_events() {
        let chat_id = Uuid::new_v4();
        let peer_id = Uuid::new_v4();
        let msg_id = Uuid::new_v4();
        let received_client_events = Arc::new(Mutex::new(Vec::<ClientEvent>::new()));
        let recv_clone = Arc::clone(&received_client_events);

        let app = Router::new().route(
            "/ws",
            get(move |ws: WebSocketUpgrade| {
                let recv = Arc::clone(&recv_clone);
                async move {
                    ws.on_upgrade(move |mut socket| async move {
                        let events = vec![
                            ServerEvent::PresenceChanged {
                                user_id: peer_id,
                                is_online: true,
                                last_seen_at: None,
                            },
                            ServerEvent::TypingChanged {
                                chat_id,
                                user_id: peer_id,
                                is_typing: true,
                            },
                            ServerEvent::TwinDraftSuggested {
                                chat_id,
                                suggested_text: "Буду к 11:00".to_owned(),
                            },
                            ServerEvent::TwinNeedsOwner {
                                chat_id,
                                message_id: msg_id,
                                reason: "Missing cafe name".to_owned(),
                            },
                        ];
                        for ev in events {
                            let _ = socket
                                .send(axum::extract::ws::Message::Text(
                                    serde_json::to_string(&ev).unwrap().into(),
                                ))
                                .await;
                        }
                        while let Some(Ok(frame)) = socket.recv().await {
                            if let axum::extract::ws::Message::Text(txt) = frame {
                                if let Ok(ce) = serde_json::from_str::<ClientEvent>(&txt) {
                                    recv.lock().unwrap().push(ce);
                                    break;
                                }
                            }
                        }
                    })
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let ctx = Arc::new(
            ClientContext::new(
                &format!("http://{addr}"),
                ":memory:",
                Some("ws-jwt".to_owned()),
            )
            .await
            .unwrap(),
        );
        let sink = Arc::new(MockEventSink::new());
        let cancel_rx = ctx.reset_ws_cancellation().await;

        let ws_task = tokio::spawn(run_ws_loop(
            Arc::clone(&ctx),
            sink.clone(),
            cancel_rx,
            BackoffConfig {
                initial: Duration::from_millis(20),
                max: Duration::from_millis(100),
            },
        ));

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let events = sink.snapshot();
                if events
                    .iter()
                    .any(|e| matches!(e, ServerEvent::TwinNeedsOwner { .. }))
                {
                    break;
                }
                sink.notify.notified().await;
            }
        })
        .await
        .expect("timed out waiting for Stage A WS events");

        assert!(
            ctx.send_ws_event(ClientEvent::Typing {
                chat_id,
                is_typing: true
            })
            .await
        );

        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                if !received_client_events.lock().unwrap().is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("timed out waiting for outbound ClientEvent::Typing");

        ctx.cancel_ws().await;
        ws_task.await.expect("ws task finished");
        server.abort();

        let events = sink.snapshot();
        assert!(events
            .iter()
            .any(|e| matches!(e, ServerEvent::PresenceChanged { user_id, is_online: true, .. } if *user_id == peer_id)));
        assert!(events
            .iter()
            .any(|e| matches!(e, ServerEvent::TypingChanged { chat_id: c, is_typing: true, .. } if *c == chat_id)));
        assert!(events
            .iter()
            .any(|e| matches!(e, ServerEvent::TwinDraftSuggested { suggested_text, .. } if suggested_text == "Буду к 11:00")));
        assert!(events.iter().any(
            |e| matches!(e, ServerEvent::TwinNeedsOwner { message_id, .. } if *message_id == msg_id)
        ));

        let sent = received_client_events.lock().unwrap().clone();
        assert_eq!(
            sent,
            vec![ClientEvent::Typing {
                chat_id,
                is_typing: true
            }]
        );
    }
}
