use chrono::Utc;
use contexta_common::{AttachmentDto, ContextaError, DeliveryStatus, MessageDto, MessageKind};
use uuid::Uuid;

use crate::http::{ApiClient, AttachmentUpload};
use crate::runtime::ClientRuntime;

/// Fetches a page of messages for a chat (write-through SQLite cache with offline fallback).
pub async fn get_messages(
    chat_id: Uuid,
    thread_id: Option<Uuid>,
    before_id: Option<Uuid>,
    limit: u32,
) -> Result<Vec<MessageDto>, ContextaError> {
    if limit == 0 || limit > 200 {
        return Err(ContextaError::Validation(
            "limit must be between 1 and 200".to_owned(),
        ));
    }

    let ctx = ClientRuntime::global().context().await?;
    match ApiClient::new(ctx.clone())
        .get_messages(chat_id, thread_id, before_id, limit)
        .await
    {
        Ok(messages) => {
            ctx.db.upsert_messages(messages.clone()).await?;
            Ok(messages)
        }
        Err(ContextaError::Network(err)) => {
            let cached = ctx
                .db
                .list_messages(chat_id, thread_id, before_id, limit)
                .await?;
            if cached.is_empty() {
                Err(ContextaError::Network(err))
            } else {
                Ok(cached)
            }
        }
        Err(err) => Err(err),
    }
}

/// Sends a text message to a chat, storing an optimistic `Sending` record in SQLite until confirmed.
pub async fn send_message(
    chat_id: Uuid,
    text: String,
    reply_to_id: Option<Uuid>,
    thread_id: Option<Uuid>,
) -> Result<MessageDto, ContextaError> {
    let trimmed = text.trim().to_owned();
    if trimmed.is_empty() {
        return Err(ContextaError::Validation(
            "message text cannot be empty".to_owned(),
        ));
    }

    let ctx = ClientRuntime::global().context().await?;
    let sender_id = ctx
        .db
        .load_profile()
        .await?
        .map(|p| p.id)
        .unwrap_or_else(Uuid::nil);

    let temp_id = Uuid::new_v4();
    let optimistic = MessageDto {
        id: temp_id,
        chat_id,
        sender_id,
        thread_id,
        reply_to_id,
        kind: MessageKind::Text,
        text: Some(trimmed.clone()),
        transcript: None,
        sent_by_twin: false,
        delivery_status: DeliveryStatus::Sending,
        attachment: None,
        created_at: Utc::now(),
        edited_at: None,
    };
    ctx.db.upsert_message(optimistic).await?;

    match ApiClient::new(ctx.clone())
        .send_message(chat_id, trimmed, reply_to_id, thread_id)
        .await
    {
        Ok(confirmed) => {
            ctx.db.replace_message(temp_id, confirmed.clone()).await?;
            Ok(confirmed)
        }
        Err(err) => {
            let _ = ctx
                .db
                .update_message_delivery_status(temp_id, DeliveryStatus::Failed)
                .await;
            Err(err)
        }
    }
}

/// Sends a recorded voice message via multipart upload, storing an optimistic `Sending` message locally.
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
    let trimmed_mime = mime_type.trim().to_owned();
    if trimmed_mime.is_empty() {
        return Err(ContextaError::Validation(
            "mime_type cannot be empty".to_owned(),
        ));
    }

    let ctx = ClientRuntime::global().context().await?;
    let sender_id = ctx
        .db
        .load_profile()
        .await?
        .map(|p| p.id)
        .unwrap_or_else(Uuid::nil);

    let temp_id = Uuid::new_v4();
    let ext = audio_extension_for_mime(&trimmed_mime);
    let file_name = format!("{temp_id}{ext}");
    let optimistic = MessageDto {
        id: temp_id,
        chat_id,
        sender_id,
        thread_id,
        reply_to_id,
        kind: MessageKind::Voice,
        text: None,
        transcript: None,
        sent_by_twin: false,
        delivery_status: DeliveryStatus::Sending,
        attachment: Some(AttachmentDto {
            url: String::new(),
            mime_type: trimmed_mime.clone(),
            file_name: Some(file_name.clone()),
            size_bytes: audio_bytes.len() as u64,
            duration_ms: Some(duration_ms),
        }),
        created_at: Utc::now(),
        edited_at: None,
    };
    ctx.db.upsert_message(optimistic).await?;

    let upload = AttachmentUpload {
        chat_id,
        bytes: audio_bytes,
        file_name,
        mime_type: trimmed_mime,
        kind: Some("voice".to_owned()),
        duration_ms: Some(duration_ms),
        caption: None,
        reply_to_id,
        thread_id,
    };

    match ApiClient::new(ctx.clone()).upload_attachment(upload).await {
        Ok(confirmed) => {
            ctx.db.replace_message(temp_id, confirmed.clone()).await?;
            Ok(confirmed)
        }
        Err(err) => {
            let _ = ctx
                .db
                .update_message_delivery_status(temp_id, DeliveryStatus::Failed)
                .await;
            Err(err)
        }
    }
}

/// Uploads a general file or media attachment to a chat via multipart form data.
pub async fn send_attachment(
    chat_id: Uuid,
    file_bytes: Vec<u8>,
    file_name: String,
    mime_type: String,
    caption: Option<String>,
    reply_to_id: Option<Uuid>,
    thread_id: Option<Uuid>,
) -> Result<MessageDto, ContextaError> {
    if file_bytes.is_empty() {
        return Err(ContextaError::Validation(
            "attachment payload cannot be empty".to_owned(),
        ));
    }
    let trimmed_name = file_name.trim().to_owned();
    let trimmed_mime = mime_type.trim().to_owned();
    if trimmed_name.is_empty() || trimmed_mime.is_empty() {
        return Err(ContextaError::Validation(
            "file_name and mime_type are required".to_owned(),
        ));
    }

    let ctx = ClientRuntime::global().context().await?;
    let upload = AttachmentUpload {
        chat_id,
        bytes: file_bytes,
        file_name: trimmed_name,
        mime_type: trimmed_mime,
        kind: None,
        duration_ms: None,
        caption,
        reply_to_id,
        thread_id,
    };

    let confirmed = ApiClient::new(ctx.clone())
        .upload_attachment(upload)
        .await?;
    ctx.db.upsert_message(confirmed.clone()).await?;
    Ok(confirmed)
}

/// Downloads raw bytes for an authenticated attachment by ID.
pub async fn download_attachment(attachment_id: Uuid) -> Result<Vec<u8>, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).download_attachment(attachment_id).await
}

/// Requests on-demand voice transcription (or retry) for an existing voice message.
pub async fn transcribe_message(message_id: Uuid) -> Result<MessageDto, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    let dto = ApiClient::new(ctx.clone())
        .transcribe_message(message_id)
        .await?;
    ctx.db.upsert_message(dto.clone()).await?;
    Ok(dto)
}

/// Edits a text message authored by the current user and updates the local SQLite cache.
pub async fn edit_message(message_id: Uuid, text: String) -> Result<MessageDto, ContextaError> {
    let trimmed = text.trim().to_owned();
    if trimmed.is_empty() {
        return Err(ContextaError::Validation(
            "message text cannot be empty".to_owned(),
        ));
    }
    let ctx = ClientRuntime::global().context().await?;
    let dto = ApiClient::new(ctx.clone())
        .edit_message(message_id, trimmed)
        .await?;
    ctx.db.upsert_message(dto.clone()).await?;
    Ok(dto)
}

/// Deletes a message authored by the current user and removes it from the local SQLite cache.
pub async fn delete_message(message_id: Uuid) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx.clone())
        .delete_message(message_id)
        .await?;
    ctx.db.delete_message(message_id).await?;
    Ok(())
}

/// Updates or clears (`None`) the semantic thread assignment of a message and syncs local cache.
pub async fn set_message_thread(
    message_id: Uuid,
    thread_id: Option<Uuid>,
) -> Result<MessageDto, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    let dto = ApiClient::new(ctx.clone())
        .set_message_thread(message_id, thread_id)
        .await?;
    ctx.db.upsert_message(dto.clone()).await?;
    Ok(dto)
}

fn audio_extension_for_mime(mime: &str) -> &'static str {
    let lower = mime.to_ascii_lowercase();
    if lower.contains("wav") {
        ".wav"
    } else if lower.contains("mp4") || lower.contains("m4a") || lower.contains("aac") {
        ".m4a"
    } else if lower.contains("mpeg") || lower.contains("mp3") {
        ".mp3"
    } else if lower.contains("webm") {
        ".webm"
    } else {
        ".ogg"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn message_validation_rejects_invalid_limits_and_empty_payloads() {
        let chat_id = Uuid::new_v4();
        assert!(matches!(
            get_messages(chat_id, None, None, 0).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            get_messages(chat_id, None, None, 201).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            send_message(chat_id, "   ".to_owned(), None, None).await,
            Err(ContextaError::Validation(_))
        ));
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
