//! Real-time WebSocket hub and `GET /ws` upgrade endpoint for per-user multi-device event delivery.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::header::AUTHORIZATION;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use contexta_common::{ConnectionState, ServerEvent};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::{broadcast, RwLock};
use uuid::Uuid;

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

/// Concurrent hub routing [`ServerEvent`] broadcasts to all active WebSocket sessions per user.
#[derive(Debug, Clone, Default)]
pub struct WsHub {
    channels: Arc<RwLock<HashMap<Uuid, broadcast::Sender<ServerEvent>>>>,
}

impl WsHub {
    /// Creates an empty [`WsHub`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Subscribes a device connection for `user_id` and returns a receiver for [`ServerEvent`]s.
    pub async fn subscribe(&self, user_id: Uuid) -> broadcast::Receiver<ServerEvent> {
        let mut guard = self.channels.write().await;
        let sender = guard
            .entry(user_id)
            .or_insert_with(|| broadcast::channel(USER_CHANNEL_CAPACITY).0);
        sender.subscribe()
    }

    /// Removes `user_id`'s channel entry once no active receivers remain.
    pub async fn cleanup_if_empty(&self, user_id: Uuid) {
        let mut guard = self.channels.write().await;
        if let Some(sender) = guard.get(&user_id) {
            if sender.receiver_count() == 0 {
                guard.remove(&user_id);
            }
        }
    }

    /// Broadcasts `event` to all connected devices of `user_id`.
    /// Returns the number of receivers that received the event.
    pub async fn send_to_user(&self, user_id: Uuid, event: ServerEvent) -> usize {
        let guard = self.channels.read().await;
        match guard.get(&user_id) {
            Some(sender) => sender.send(event).unwrap_or(0),
            None => 0,
        }
    }

    /// Broadcasts `event` to all connected devices across a set of `user_ids`.
    pub async fn broadcast_to_users(&self, user_ids: &[Uuid], event: ServerEvent) {
        let guard = self.channels.read().await;
        for user_id in user_ids {
            if let Some(sender) = guard.get(user_id) {
                let _ = sender.send(event.clone());
            }
        }
    }

    /// Returns `true` if `user_id` currently has at least one active WebSocket subscriber.
    pub async fn is_user_online(&self, user_id: Uuid) -> bool {
        let guard = self.channels.read().await;
        guard
            .get(&user_id)
            .is_some_and(|sender| sender.receiver_count() > 0)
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

async fn handle_socket(socket: WebSocket, state: AppState, user_id: Uuid) {
    let mut rx = state.ws.subscribe(user_id).await;
    let (mut ws_tx, mut ws_rx) = socket.split();

    let connected = ServerEvent::ConnectionStateChanged {
        state: ConnectionState::Connected,
    };
    if let Ok(payload) = serde_json::to_string(&connected) {
        if ws_tx.send(Message::Text(payload.into())).await.is_err() {
            drop(rx);
            state.ws.cleanup_if_empty(user_id).await;
            return;
        }
    }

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
                    Some(Ok(Message::Text(_))) | Some(Ok(Message::Binary(_))) => {}
                    Some(Err(err)) => {
                        tracing::debug!(%user_id, error = %err, "WebSocket read error");
                        break;
                    }
                }
            }
        }
    }

    drop(rx);
    state.ws.cleanup_if_empty(user_id).await;

    let _ = sqlx::query!(
        r#"
        UPDATE users
        SET last_seen_at = NOW()
        WHERE id = $1
        "#,
        user_id
    )
    .execute(&state.db)
    .await;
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

        let mut dev1 = hub.subscribe(user_id).await;
        let mut dev2 = hub.subscribe(user_id).await;
        assert!(hub.is_user_online(user_id).await);

        let event = ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Connected,
        };
        let delivered = hub.send_to_user(user_id, event.clone()).await;
        assert_eq!(delivered, 2);
        assert_eq!(dev1.recv().await.expect("dev1 event"), event);
        assert_eq!(dev2.recv().await.expect("dev2 event"), event);

        drop(dev1);
        hub.cleanup_if_empty(user_id).await;
        assert!(hub.is_user_online(user_id).await);

        drop(dev2);
        hub.cleanup_if_empty(user_id).await;
        assert!(!hub.is_user_online(user_id).await);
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
