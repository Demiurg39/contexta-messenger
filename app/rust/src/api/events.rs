use std::sync::Arc;

use chrono::{DateTime, Utc};
pub use contexta_common::ServerEvent;
use contexta_common::{
    ChatSummary, ClientEvent, ConnectionState, ContextaError, DeliveryStatus, FraudAlertDto,
    MemoryItemDto, MessageDto, ThreadDto,
};
use flutter_rust_bridge::frb;
use uuid::Uuid;

use crate::frb_generated::StreamSink;
use crate::runtime::ClientRuntime;
use crate::ws::{self, BackoffConfig, EventSink, FrbEventSink};

#[frb(mirror(ServerEvent))]
pub enum _ServerEvent {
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

/// Subscribes the Flutter client to real-time [`ServerEvent`] updates over an auto-reconnecting
/// WebSocket connection, syncing each event into SQLite before forwarding to Dart.
pub async fn subscribe_events(sink: StreamSink<ServerEvent>) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    let cancel_rx = ctx.reset_ws_cancellation().await;
    let wrapped_sink: Arc<dyn EventSink> = Arc::new(FrbEventSink(sink));

    tokio::spawn(ws::run_ws_loop(
        ctx,
        wrapped_sink,
        cancel_rx,
        BackoffConfig::default(),
    ));

    Ok(())
}

/// Cleanly disconnects any active real-time WebSocket subscription.
pub async fn disconnect_events() -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ctx.cancel_ws().await;
    Ok(())
}

/// Sends a real-time typing indicator (`ClientEvent::Typing`) over the active WebSocket.
/// Acts as a silent no-op if the WebSocket is currently disconnected.
pub async fn send_typing(chat_id: String, is_typing: bool) -> Result<(), ContextaError> {
    let parsed_chat_id = Uuid::parse_str(chat_id.trim())
        .map_err(|err| ContextaError::Validation(format!("invalid chat_id: {err}")))?;
    let ctx = ClientRuntime::global().context().await?;
    let _ = ctx
        .send_ws_event(ClientEvent::Typing {
            chat_id: parsed_chat_id,
            is_typing,
        })
        .await;
    Ok(())
}
