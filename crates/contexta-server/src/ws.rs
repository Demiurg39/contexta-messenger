//! Real-time WebSocket hub managing per-user event broadcast channels across multiple devices.

use std::collections::HashMap;
use std::sync::Arc;

use contexta_common::ServerEvent;
use tokio::sync::{broadcast, RwLock};
use uuid::Uuid;

/// Capacity of each user's broadcast channel buffer.
const USER_CHANNEL_CAPACITY: usize = 256;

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

#[cfg(test)]
mod tests {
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
}
