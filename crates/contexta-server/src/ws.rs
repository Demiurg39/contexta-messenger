//! Real-time WebSocket hub, presence tracking, typing fan-out, and `GET /ws` upgrade endpoint.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::header::AUTHORIZATION;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use chrono::Utc;
use contexta_common::{ClientEvent, ConnectionState, ServerEvent};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::{broadcast, RwLock};
use uuid::Uuid;

use crate::ai::worker::AiJob;
use crate::auth::{extract_bearer_token, verify_jwt};
use crate::error::ApiError;
use crate::state::AppState;

/// Capacity of each user's broadcast channel buffer.
const USER_CHANNEL_CAPACITY: usize = 256;

/// Interval between server-initiated WebSocket ping heartbeat frames.
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);

/// Optional query parameters accepted by `GET /ws`.
#[derive(Debug, Clone, Deserialize)]
pub struct WsAuthQuery {
    pub token: Option<String>,
}

#[derive(Debug, Default)]
struct WsHubInner {
    channels: HashMap<Uuid, broadcast::Sender<ServerEvent>>,
    active_connections: HashMap<Uuid, usize>,
    offline_since: HashMap<Uuid, Instant>,
}

/// Concurrent hub routing [`ServerEvent`] broadcasts and tracking ref-counted multi-device presence.
#[derive(Debug, Clone, Default)]
pub struct WsHub {
    inner: Arc<RwLock<WsHubInner>>,
}

impl WsHub {
    /// Creates an empty [`WsHub`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a new device connection for `user_id` and returns `(rx, became_online)` where
    /// `became_online` is `true` only when transitioning from 0 to 1 active connections.
    pub async fn connect(&self, user_id: Uuid) -> (broadcast::Receiver<ServerEvent>, bool) {
        let mut guard = self.inner.write().await;
        let count = guard.active_connections.entry(user_id).or_insert(0);
        let became_online = *count == 0;
        *count += 1;
        guard.offline_since.remove(&user_id);

        let sender = guard
            .channels
            .entry(user_id)
            .or_insert_with(|| broadcast::channel(USER_CHANNEL_CAPACITY).0);
        (sender.subscribe(), became_online)
    }

    /// Unregisters one device connection for `user_id` and returns `true` only when transitioning
    /// from 1 to 0 active connections (last device disconnected).
    pub async fn disconnect(&self, user_id: Uuid) -> bool {
        let mut guard = self.inner.write().await;
        let became_offline = match guard.active_connections.get_mut(&user_id) {
            Some(count) if *count > 1 => {
                *count -= 1;
                false
            }
            Some(_) => {
                guard.active_connections.remove(&user_id);
                guard.offline_since.insert(user_id, Instant::now());
                true
            }
            None => false,
        };

        if let Some(sender) = guard.channels.get(&user_id) {
            if sender.receiver_count() == 0 {
                guard.channels.remove(&user_id);
            }
        }

        became_offline
    }

    /// Subscribes a device connection for `user_id` and returns a receiver for [`ServerEvent`]s.
    pub async fn subscribe(&self, user_id: Uuid) -> broadcast::Receiver<ServerEvent> {
        self.connect(user_id).await.0
    }

    /// Synchronizes connection state and removes `user_id`'s channel entry once no active
    /// receivers remain.
    pub async fn cleanup_if_empty(&self, user_id: Uuid) {
        let mut guard = self.inner.write().await;
        let remaining = guard
            .channels
            .get(&user_id)
            .map(broadcast::Sender::receiver_count)
            .unwrap_or(0);
        if remaining == 0 {
            guard.channels.remove(&user_id);
            if guard.active_connections.remove(&user_id).is_some() {
                guard.offline_since.insert(user_id, Instant::now());
            }
        } else if let Some(count) = guard.active_connections.get_mut(&user_id) {
            *count = (*count).min(remaining);
        }
    }

    /// Broadcasts `event` to all connected devices of `user_id`.
    /// Returns the number of receivers that received the event.
    pub async fn send_to_user(&self, user_id: Uuid, event: ServerEvent) -> usize {
        let guard = self.inner.read().await;
        match guard.channels.get(&user_id) {
            Some(sender) => sender.send(event).unwrap_or(0),
            None => 0,
        }
    }

    /// Broadcasts `event` to all connected devices across a set of `user_ids`.
    pub async fn broadcast_to_users(&self, user_ids: &[Uuid], event: ServerEvent) {
        let guard = self.inner.read().await;
        for user_id in user_ids {
            if let Some(sender) = guard.channels.get(user_id) {
                let _ = sender.send(event.clone());
            }
        }
    }

    /// Returns `true` if `user_id` currently has at least one active WebSocket connection.
    pub async fn is_user_online(&self, user_id: Uuid) -> bool {
        let guard = self.inner.read().await;
        guard
            .active_connections
            .get(&user_id)
            .copied()
            .unwrap_or(0)
            > 0
    }

    /// Returns the number of active WebSocket connections for `user_id`.
    pub async fn active_connection_count(&self, user_id: Uuid) -> usize {
        let guard = self.inner.read().await;
        guard
            .active_connections
            .get(&user_id)
            .copied()
            .unwrap_or(0)
    }

    /// Returns the monotonic [`Instant`] when `user_id`'s last socket disconnected, or `None` if
    /// the user is currently online or has never connected since server startup.
    pub async fn offline_since(&self, user_id: Uuid) -> Option<Instant> {
        let guard = self.inner.read().await;
        if guard
            .active_connections
            .get(&user_id)
            .copied()
            .unwrap_or(0)
            > 0
        {
            return None;
        }
        guard.offline_since.get(&user_id).copied()
    }

    /// Overrides the recorded `offline_since` timestamp for `user_id` (primarily for tests).
    pub async fn set_offline_since(&self, user_id: Uuid, at: Instant) {
        let mut guard = self.inner.write().await;
        guard.active_connections.remove(&user_id);
        guard.offline_since.insert(user_id, at);
    }
}

/// Builds the `/ws` WebSocket sub-router.
pub fn router() -> Router<AppState> {
    Router::new().route("/ws", get(ws_upgrade_handler))
}

/// Extracts a JWT token from either `Authorization: Bearer <token>` or `?token=...`.
pub fn resolve_ws_token<'a>(headers: &'a HeaderMap, query: &'a WsAuthQuery) -> Option<&'a str> {
    if let Some(header_val) = headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(token) = extract_bearer_token(header_val) {
            return Some(token);
        }
    }
    query
        .token
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
}

async fn ws_upgrade_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<WsAuthQuery>,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let token = resolve_ws_token(&headers, &query)
        .ok_or_else(|| ApiError::unauthorized("missing WebSocket authentication token"))?;
    let user_id = verify_jwt(token, &state.jwt)?;

    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state, user_id)))
}

async fn fetch_shared_chat_peers(state: &AppState, user_id: Uuid) -> Vec<Uuid> {
    match sqlx::query!(
        r#"
        SELECT DISTINCT cm2.user_id
        FROM chat_members cm1
        INNER JOIN chat_members cm2 ON cm2.chat_id = cm1.chat_id
        WHERE cm1.user_id = $1
          AND cm2.user_id <> $1
        "#,
        user_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows.into_iter().map(|r| r.user_id).collect(),
        Err(err) => {
            tracing::warn!(%user_id, error = %err, "failed querying peers for presence broadcast");
            Vec::new()
        }
    }
}

async fn handle_client_text_frame(state: &AppState, user_id: Uuid, raw: &str) {
    let Ok(event) = serde_json::from_str::<ClientEvent>(raw) else {
        tracing::debug!(%user_id, "ignoring unrecognized client WebSocket frame");
        return;
    };

    match event {
        ClientEvent::Typing { chat_id, is_typing } => {
            let member_rows = match sqlx::query!(
                r#"
                SELECT user_id
                FROM chat_members
                WHERE chat_id = $1
                "#,
                chat_id
            )
            .fetch_all(&state.db)
            .await
            {
                Ok(rows) => rows,
                Err(err) => {
                    tracing::warn!(%chat_id, %user_id, error = %err, "failed loading chat members for typing event");
                    return;
                }
            };

            if !member_rows.iter().any(|r| r.user_id == user_id) {
                return;
            }

            let recipients: Vec<Uuid> = member_rows
                .into_iter()
                .map(|r| r.user_id)
                .filter(|id| *id != user_id)
                .collect();

            if !recipients.is_empty() {
                state
                    .ws
                    .broadcast_to_users(
                        &recipients,
                        ServerEvent::TypingChanged {
                            chat_id,
                            user_id,
                            is_typing,
                        },
                    )
                    .await;
            }

            state.enqueue_ai_job(AiJob::TypingActivity {
                chat_id,
                user_id,
                is_typing,
            });
        }
    }
}

async fn handle_socket(socket: WebSocket, state: AppState, user_id: Uuid) {
    let (mut rx, became_online) = state.ws.connect(user_id).await;
    let (mut ws_tx, mut ws_rx) = socket.split();

    if became_online {
        let peers = fetch_shared_chat_peers(&state, user_id).await;
        if !peers.is_empty() {
            state
                .ws
                .broadcast_to_users(
                    &peers,
                    ServerEvent::PresenceChanged {
                        user_id,
                        is_online: true,
                        last_seen_at: None,
                    },
                )
                .await;
        }
    }

    let connected = ServerEvent::ConnectionStateChanged {
        state: ConnectionState::Connected,
    };
    let mut initial_ok = true;
    if let Ok(payload) = serde_json::to_string(&connected) {
        if ws_tx.send(Message::Text(payload.into())).await.is_err() {
            initial_ok = false;
        }
    }

    if initial_ok {
        let mut heartbeat = tokio::time::interval(HEARTBEAT_INTERVAL);
        heartbeat.tick().await;

        loop {
            tokio::select! {
                event = rx.recv() => {
                    match event {
                        Ok(ev) => {
                            match serde_json::to_string(&ev) {
                                Ok(json) => {
                                    if ws_tx.send(Message::Text(json.into())).await.is_err() {
                                        break;
                                    }
                                }
                                Err(err) => {
                                    tracing::warn!(error = %err, "failed to serialize ServerEvent");
                                }
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(skipped)) => {
                            tracing::warn!(%user_id, skipped, "WebSocket client lagged behind broadcast");
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                _ = heartbeat.tick() => {
                    if ws_tx.send(Message::Ping(Vec::new().into())).await.is_err() {
                        break;
                    }
                }
                incoming = ws_rx.next() => {
                    match incoming {
                        Some(Ok(Message::Ping(payload))) => {
                            if ws_tx.send(Message::Pong(payload)).await.is_err() {
                                break;
                            }
                        }
                        Some(Ok(Message::Pong(_))) => {}
                        Some(Ok(Message::Close(_))) | None => break,
                        Some(Ok(Message::Text(text))) => {
                            handle_client_text_frame(&state, user_id, text.as_str()).await;
                        }
                        Some(Ok(Message::Binary(_))) => {}
                        Some(Err(err)) => {
                            tracing::debug!(%user_id, error = %err, "WebSocket read error");
                            break;
                        }
                    }
                }
            }
        }
    }

    drop(rx);
    let became_offline = state.ws.disconnect(user_id).await;

    if became_offline {
        let now = Utc::now();
        let _ = sqlx::query!(
            r#"
            UPDATE users
            SET last_seen_at = $2
            WHERE id = $1
            "#,
            user_id,
            now
        )
        .execute(&state.db)
        .await;

        let peers = fetch_shared_chat_peers(&state, user_id).await;
        if !peers.is_empty() {
            state
                .ws
                .broadcast_to_users(
                    &peers,
                    ServerEvent::PresenceChanged {
                        user_id,
                        is_online: false,
                        last_seen_at: Some(now),
                    },
                )
                .await;
        }

        state.enqueue_ai_job(AiJob::UserWentOffline { user_id });
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;
    use contexta_common::ConnectionState;

    use super::*;

    #[tokio::test]
    async fn ws_hub_delivers_to_multiple_devices_and_cleans_up() {
        let hub = WsHub::new();
        let user_id = Uuid::new_v4();

        assert!(!hub.is_user_online(user_id).await);
        assert_eq!(hub.active_connection_count(user_id).await, 0);
        assert!(hub.offline_since(user_id).await.is_none());

        let (mut dev1, became_online_1) = hub.connect(user_id).await;
        assert!(became_online_1);
        assert!(hub.is_user_online(user_id).await);
        assert_eq!(hub.active_connection_count(user_id).await, 1);

        let (mut dev2, became_online_2) = hub.connect(user_id).await;
        assert!(!became_online_2);
        assert!(hub.is_user_online(user_id).await);
        assert_eq!(hub.active_connection_count(user_id).await, 2);

        let event = ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Connected,
        };
        let delivered = hub.send_to_user(user_id, event.clone()).await;
        assert_eq!(delivered, 2);
        assert_eq!(dev1.recv().await.expect("dev1 event"), event);
        assert_eq!(dev2.recv().await.expect("dev2 event"), event);

        drop(dev1);
        let became_offline_1 = hub.disconnect(user_id).await;
        assert!(!became_offline_1);
        assert!(hub.is_user_online(user_id).await);
        assert_eq!(hub.active_connection_count(user_id).await, 1);
        assert!(hub.offline_since(user_id).await.is_none());

        drop(dev2);
        let became_offline_2 = hub.disconnect(user_id).await;
        assert!(became_offline_2);
        assert!(!hub.is_user_online(user_id).await);
        assert_eq!(hub.active_connection_count(user_id).await, 0);
        assert!(hub.offline_since(user_id).await.is_some());

        // Reconnecting clears offline_since and fires became_online again.
        let (_dev3, became_online_3) = hub.connect(user_id).await;
        assert!(became_online_3);
        assert!(hub.offline_since(user_id).await.is_none());
    }

    #[test]
    fn resolve_ws_token_prefers_authorization_header_then_query() {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer hdr-tok"));
        let query = WsAuthQuery {
            token: Some("qry-tok".to_owned()),
        };
        assert_eq!(resolve_ws_token(&headers, &query), Some("hdr-tok"));

        let empty_headers = HeaderMap::new();
        assert_eq!(resolve_ws_token(&empty_headers, &query), Some("qry-tok"));

        let empty_query = WsAuthQuery { token: None };
        assert_eq!(resolve_ws_token(&empty_headers, &empty_query), None);
    }
}
