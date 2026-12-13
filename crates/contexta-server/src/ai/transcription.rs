//! Voice note transcription pipeline step using [`crate::ai::traits::TranscriptionProvider`].

use contexta_common::ServerEvent;
use uuid::Uuid;

use crate::ai::traits::AiError;
use crate::chats;
use crate::messages;
use crate::state::AppState;

/// Transcribes a voice message from [`crate::storage::StorageProvider`], persists `messages.transcript`,
/// broadcasts `ServerEvent::MessageUpdated`, and returns the transcript for downstream AI steps.
pub async fn transcribe_voice_message(
    state: &AppState,
    message_id: Uuid,
    chat_id: Uuid,
) -> Option<String> {
    let attachment = match sqlx::query!(
        r#"
        SELECT storage_key, file_name, mime_type
        FROM attachments
        WHERE message_id = $1
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        message_id
    )
    .fetch_optional(&state.db)
    .await
    {
        Ok(Some(row)) => row,
        Ok(None) => {
            tracing::debug!(%message_id, "voice message has no attachment row to transcribe");
            return None;
        }
        Err(err) => {
            tracing::warn!(%message_id, error = %err, "failed to load voice attachment metadata");
            return None;
        }
    };

    let bytes = match state.storage.get(&attachment.storage_key).await {
        Ok(data) => data,
        Err(err) => {
            tracing::warn!(
                %message_id,
                key = %attachment.storage_key,
                error = %err,
                "failed to read voice bytes from storage"
            );
            return None;
        }
    };

    let filename = attachment
        .file_name
        .unwrap_or_else(|| format!("{message_id}.ogg"));

    let transcript = match state
        .ai
        .transcription
        .transcribe(bytes, &filename, &attachment.mime_type)
        .await
    {
        Ok(text) if !text.trim().is_empty() => text.trim().to_owned(),
        Ok(_) => return None,
        Err(AiError::Disabled) => return None,
        Err(err) => {
            tracing::warn!(%message_id, error = %err, "voice transcription failed");
            return None;
        }
    };

    if let Err(err) = sqlx::query!(
        r#"
        UPDATE messages
        SET transcript = $2
        WHERE id = $1
        "#,
        message_id,
        transcript
    )
    .execute(&state.db)
    .await
    {
        tracing::warn!(%message_id, error = %err, "failed to persist message transcript");
        return Some(transcript);
    }

    if let Ok(Some(updated_msg)) = messages::fetch_message_dto(&state.db, message_id).await {
        if let Ok(members) = chats::chat_member_ids(&state.db, chat_id).await {
            state
                .ws
                .broadcast_to_users(
                    &members,
                    ServerEvent::MessageUpdated {
                        message: updated_msg,
                    },
                )
                .await;
        }
    }

    Some(transcript)
}
