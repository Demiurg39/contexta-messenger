use chrono::{DateTime, Utc};
pub use contexta_common::ServerEvent;
use contexta_common::{
    ConnectionState, ContextaError, DeliveryStatus, FraudAlertDto, MemoryItemDto, MessageDto,
    ThreadDto,
};
use flutter_rust_bridge::frb;
use uuid::Uuid;

use crate::frb_generated::StreamSink;

#[frb(mirror(ServerEvent))]
pub enum _ServerEvent {
    ConnectionStateChanged {
        state: ConnectionState,
    },
    MessageReceived {
        message: MessageDto,
    },
    MessageUpdated {
        message: MessageDto,
    },
    MessageDeleted {
        chat_id: Uuid,
        message_id: Uuid,
    },
    DeliveryStatusUpdated {
        chat_id: Uuid,
        message_id: Uuid,
        status: DeliveryStatus,
    },
    TypingIndicator {
        chat_id: Uuid,
        user_id: Uuid,
        is_typing: bool,
    },
    PresenceUpdated {
        user_id: Uuid,
        is_online: bool,
        last_seen_at: Option<DateTime<Utc>>,
    },
    ThreadUpdated {
        thread: ThreadDto,
    },
    MemoryExtracted {
        memory: MemoryItemDto,
    },
    MemoryUpdated {
        memory: MemoryItemDto,
    },
    FraudAlertRaised {
        alert: FraudAlertDto,
    },
    TwinDraftSuggested {
        chat_id: Uuid,
        suggested_text: String,
    },
}

pub(crate) fn initial_connection_events() -> Vec<ServerEvent> {
    vec![
        ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Connecting,
        },
        ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Connected,
        },
    ]
}

/// Subscribes the Flutter client to real-time [`ServerEvent`] updates over a `StreamSink`.
pub fn subscribe_events(sink: StreamSink<ServerEvent>) -> Result<(), ContextaError> {
    for event in initial_connection_events() {
        sink.add(event)
            .map_err(|err| ContextaError::Internal(format!("failed to emit event: {err}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_connection_events_transition_from_connecting_to_connected() {
        let events = initial_connection_events();
        assert_eq!(
            events,
            vec![
                ServerEvent::ConnectionStateChanged {
                    state: ConnectionState::Connecting,
                },
                ServerEvent::ConnectionStateChanged {
                    state: ConnectionState::Connected,
                },
            ]
        );
    }
}
