//! Real-time WebSocket and client stream events.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{
    ChatSummary, DeliveryStatus, FraudAlertDto, MemoryItemDto, MessageDto, ThreadDto,
};

/// Real-time transport connection lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Connecting,
    Connected,
    Reconnecting,
    Disconnected,
}

/// Real-time client-to-server events sent over an active WebSocket connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum ClientEvent {
    Typing { chat_id: Uuid, is_typing: bool },
}

/// Real-time server push events delivered over WebSocket and bridged to Flutter via `StreamSink`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum ServerEvent {
    ConnectionStateChanged {
        state: ConnectionState,
    },
    ChatCreated {
        chat: ChatSummary,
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
    TypingChanged {
        chat_id: Uuid,
        user_id: Uuid,
        is_typing: bool,
    },
    PresenceChanged {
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
    TwinNeedsOwner {
        chat_id: Uuid,
        message_id: Uuid,
        reason: String,
    },
    TranscriptionFailed {
        chat_id: Uuid,
        message_id: Uuid,
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;
    use crate::models::{ChatKind, FraudSeverity, MemoryKind, MemoryVisibility, MessageKind};

    fn sample_time() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 13, 12, 30, 0).unwrap()
    }

    fn sample_message() -> MessageDto {
        MessageDto {
            id: Uuid::new_v4(),
            chat_id: Uuid::new_v4(),
            sender_id: Uuid::new_v4(),
            thread_id: None,
            reply_to_id: None,
            kind: MessageKind::Text,
            text: Some("Hello Contexta".to_owned()),
            transcript: None,
            sent_by_twin: false,
            delivery_status: DeliveryStatus::Sent,
            attachment: None,
            created_at: sample_time(),
            edited_at: None,
        }
    }

    #[test]
    fn connection_state_json_roundtrip() {
        for state in [
            ConnectionState::Connecting,
            ConnectionState::Connected,
            ConnectionState::Reconnecting,
            ConnectionState::Disconnected,
        ] {
            let json = serde_json::to_string(&state).expect("serialize ConnectionState");
            let decoded: ConnectionState =
                serde_json::from_str(&json).expect("deserialize ConnectionState");
            assert_eq!(decoded, state);
        }
    }

    #[test]
    fn server_event_all_variants_json_roundtrip() {
        let chat_id = Uuid::new_v4();
        let message = sample_message();
        let thread = ThreadDto {
            id: Uuid::new_v4(),
            chat_id,
            title: "Release Planning".to_owned(),
            summary: Some("Milestones for Q1".to_owned()),
            color_idx: 1,
            message_count: 5,
            last_message_at: Some(sample_time()),
        };
        let memory = MemoryItemDto {
            id: Uuid::new_v4(),
            chat_id,
            source_message_id: Some(message.id),
            kind: MemoryKind::Decision,
            content: "Use pgvector HNSW with cosine distance".to_owned(),
            visibility: MemoryVisibility::Shareable,
            is_done: false,
            due_at: None,
            created_at: sample_time(),
        };
        let alert = FraudAlertDto {
            id: Uuid::new_v4(),
            chat_id,
            message_id: Some(message.id),
            severity: FraudSeverity::Critical,
            category: "credential_harvesting".to_owned(),
            reason: "Sender asked for verification code".to_owned(),
            confidence: 0.99,
            is_dismissed: false,
            created_at: sample_time(),
        };

        let chat = ChatSummary {
            id: chat_id,
            kind: ChatKind::Direct,
            title: "Alice".to_owned(),
            avatar_url: None,
            last_message_preview: None,
            last_message_at: None,
            unread_count: 0,
            twin_enabled: false,
            is_muted: false,
            is_archived: false,
            is_online: true,
            last_seen_at: Some(sample_time()),
            needs_owner_reason: None,
            needs_owner_message_id: None,
            is_blocked: false,
        };

        let client_event = ClientEvent::Typing {
            chat_id,
            is_typing: true,
        };
        let client_json = serde_json::to_string(&client_event).expect("serialize ClientEvent");
        let decoded_client: ClientEvent =
            serde_json::from_str(&client_json).expect("deserialize ClientEvent");
        assert_eq!(decoded_client, client_event);

        let events = vec![
            ServerEvent::ConnectionStateChanged {
                state: ConnectionState::Connected,
            },
            ServerEvent::ChatCreated { chat },
            ServerEvent::MessageReceived {
                message: message.clone(),
            },
            ServerEvent::MessageUpdated {
                message: message.clone(),
            },
            ServerEvent::MessageDeleted {
                chat_id,
                message_id: message.id,
            },
            ServerEvent::DeliveryStatusUpdated {
                chat_id,
                message_id: message.id,
                status: DeliveryStatus::Read,
            },
            ServerEvent::TypingChanged {
                chat_id,
                user_id: Uuid::new_v4(),
                is_typing: true,
            },
            ServerEvent::PresenceChanged {
                user_id: Uuid::new_v4(),
                is_online: false,
                last_seen_at: Some(sample_time()),
            },
            ServerEvent::ThreadUpdated { thread },
            ServerEvent::MemoryExtracted {
                memory: memory.clone(),
            },
            ServerEvent::MemoryUpdated { memory },
            ServerEvent::FraudAlertRaised { alert },
            ServerEvent::TwinDraftSuggested {
                chat_id,
                suggested_text: "I'll send the slides after lunch.".to_owned(),
            },
            ServerEvent::TwinNeedsOwner {
                chat_id,
                message_id: message.id,
                reason: "Requested cafe name not found in chat context".to_owned(),
            },
            ServerEvent::TranscriptionFailed {
                chat_id,
                message_id: message.id,
                reason: "Invalid audio format".to_owned(),
            },
        ];

        for event in events {
            let json = serde_json::to_string(&event).expect("serialize ServerEvent");
            let decoded: ServerEvent =
                serde_json::from_str(&json).expect("deserialize ServerEvent");
            assert_eq!(decoded, event);
        }
    }
}
