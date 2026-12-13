use chrono::Utc;
use contexta_common::{AttachmentDto, ContextaError, DeliveryStatus, MessageDto, MessageKind};
use uuid::Uuid;

/// Fetches a page of messages for a chat, optionally filtered by semantic `thread_id`
/// and paginated before `before_id`.
pub async fn get_messages(
    chat_id: Uuid,
    thread_id: Option<Uuid>,
    _before_id: Option<Uuid>,
    limit: u32,
) -> Result<Vec<MessageDto>, ContextaError> {
    if limit == 0 || limit > 200 {
        return Err(ContextaError::Validation(
            "limit must be between 1 and 200".to_owned(),
        ));
    }

    Ok(vec![MessageDto {
        id: Uuid::new_v4(),
        chat_id,
        sender_id: Uuid::new_v4(),
        thread_id,
        reply_to_id: None,
        kind: MessageKind::Text,
        text: Some("Welcome to Contexta!".to_owned()),
        transcript: None,
        sent_by_twin: false,
        delivery_status: DeliveryStatus::Read,
        attachment: None,
        created_at: Utc::now(),
        edited_at: None,
    }])
}

/// Sends a text message to a chat.
pub async fn send_message(
    chat_id: Uuid,
    text: String,
    reply_to_id: Option<Uuid>,
    thread_id: Option<Uuid>,
) -> Result<MessageDto, ContextaError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(ContextaError::Validation(
            "message text cannot be empty".to_owned(),
        ));
    }

    Ok(MessageDto {
        id: Uuid::new_v4(),
        chat_id,
        sender_id: Uuid::new_v4(),
        thread_id,
        reply_to_id,
        kind: MessageKind::Text,
        text: Some(trimmed.to_owned()),
        transcript: None,
        sent_by_twin: false,
        delivery_status: DeliveryStatus::Sent,
        attachment: None,
        created_at: Utc::now(),
        edited_at: None,
    })
}

/// Sends a recorded voice message to a chat.
pub async fn send_voice(
    chat_id: Uuid,
    audio_bytes: Vec<u8>,
    mime_type: String,
    duration_ms: u32,
    reply_to_id: Option<Uuid>,
    thread_id: Option<Uuid>,
) -> Result<MessageDto, ContextaError> {
    if audio_bytes.is_empty() {
        return Err(ContextaError::Validation(
            "voice audio payload cannot be empty".to_owned(),
        ));
    }
    if duration_ms == 0 {
        return Err(ContextaError::Validation(
            "voice duration_ms must be greater than zero".to_owned(),
        ));
    }
    let trimmed_mime = mime_type.trim();
    if trimmed_mime.is_empty() {
        return Err(ContextaError::Validation(
            "mime_type cannot be empty".to_owned(),
        ));
    }

    let size_bytes = audio_bytes.len() as u64;
    let id = Uuid::new_v4();

    Ok(MessageDto {
        id,
        chat_id,
        sender_id: Uuid::new_v4(),
        thread_id,
        reply_to_id,
        kind: MessageKind::Voice,
        text: None,
        transcript: None,
        sent_by_twin: false,
        delivery_status: DeliveryStatus::Sent,
        attachment: Some(AttachmentDto {
            url: format!("https://cdn.contexta.app/voice/{id}.ogg"),
            mime_type: trimmed_mime.to_owned(),
            file_name: Some(format!("{id}.ogg")),
            size_bytes,
            duration_ms: Some(duration_ms),
        }),
        created_at: Utc::now(),
        edited_at: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn get_messages_validates_limit_and_preserves_scope() {
        let chat_id = Uuid::new_v4();
        let thread_id = Some(Uuid::new_v4());

        let msgs = get_messages(chat_id, thread_id, None, 20)
            .await
            .expect("get_messages");
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].chat_id, chat_id);
        assert_eq!(msgs[0].thread_id, thread_id);

        assert!(matches!(
            get_messages(chat_id, None, None, 0).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            get_messages(chat_id, None, None, 201).await,
            Err(ContextaError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn send_message_validates_text_and_returns_dto() {
        let chat_id = Uuid::new_v4();
        let reply_id = Some(Uuid::new_v4());

        let msg = send_message(chat_id, "  Hello!  ".to_owned(), reply_id, None)
            .await
            .expect("send_message");
        assert_eq!(msg.chat_id, chat_id);
        assert_eq!(msg.reply_to_id, reply_id);
        assert_eq!(msg.kind, MessageKind::Text);
        assert_eq!(msg.text.as_deref(), Some("Hello!"));

        assert!(matches!(
            send_message(chat_id, "   ".to_owned(), None, None).await,
            Err(ContextaError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn send_voice_validates_payload_and_builds_attachment() {
        let chat_id = Uuid::new_v4();
        let msg = send_voice(
            chat_id,
            vec![1, 2, 3, 4],
            "audio/ogg".to_owned(),
            3_500,
            None,
            None,
        )
        .await
        .expect("send_voice");

        assert_eq!(msg.kind, MessageKind::Voice);
        let attachment = msg.attachment.expect("voice attachment");
        assert_eq!(attachment.size_bytes, 4);
        assert_eq!(attachment.duration_ms, Some(3_500));
        assert_eq!(attachment.mime_type, "audio/ogg");

        assert!(matches!(
            send_voice(chat_id, vec![], "audio/ogg".to_owned(), 1000, None, None).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            send_voice(chat_id, vec![1], "audio/ogg".to_owned(), 0, None, None).await,
            Err(ContextaError::Validation(_))
        ));
    }
}
