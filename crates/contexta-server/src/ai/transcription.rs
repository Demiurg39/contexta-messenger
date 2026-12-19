//! Voice note transcription pipeline step using [`crate::ai::traits::TranscriptionProvider`].

use contexta_common::ServerEvent;
use uuid::Uuid;

use crate::ai::traits::AiError;
use crate::chats;
use crate::messages;
use crate::state::AppState;

/// Strips model control/diarization tokens such as `<|speaker:0|>`, `<|lang:ru|>`, `<|end|>`
/// and normalizes whitespace.
pub fn sanitize_transcript(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("<|") {
        cleaned.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        if let Some(end) = after_open.find("|>") {
            cleaned.push(' ');
            rest = &after_open[end + 2..];
        } else {
            // Unclosed control marker: keep trailing text safely.
            cleaned.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    cleaned.push_str(rest);
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

async fn broadcast_transcription_failed(
    state: &AppState,
    chat_id: Uuid,
    message_id: Uuid,
    reason: impl Into<String>,
) {
    let reason = reason.into();
    if let Ok(members) = chats::chat_member_ids(&state.db, chat_id).await {
        state
            .ws
            .broadcast_to_users(
                &members,
                ServerEvent::TranscriptionFailed {
                    chat_id,
                    message_id,
                    reason,
                },
            )
            .await;
    }
}

/// Transcribes a voice message from [`crate::storage::StorageProvider`], strips diarization tokens,
/// persists `messages.transcript`, broadcasts `ServerEvent::MessageUpdated` (or
/// `ServerEvent::TranscriptionFailed` on failure), and returns the clean transcript for downstream
/// AI steps.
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
            broadcast_transcription_failed(state, chat_id, message_id, "Audio attachment missing")
                .await;
            return None;
        }
        Err(err) => {
            tracing::warn!(%message_id, error = %err, "failed to load voice attachment metadata");
            broadcast_transcription_failed(
                state,
                chat_id,
                message_id,
                "Failed to load audio metadata",
            )
            .await;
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
            broadcast_transcription_failed(
                state,
                chat_id,
                message_id,
                "Failed to read audio file",
            )
            .await;
            return None;
        }
    };

    let filename = attachment
        .file_name
        .unwrap_or_else(|| format!("{message_id}.wav"));

    let raw_transcript = match state
        .ai
        .transcription
        .transcribe(bytes, &filename, &attachment.mime_type)
        .await
    {
        Ok(text) => text,
        Err(AiError::Disabled) => {
            broadcast_transcription_failed(
                state,
                chat_id,
                message_id,
                "AI transcription is disabled",
            )
            .await;
            return None;
        }
        Err(err) => {
            tracing::warn!(%message_id, error = %err, "voice transcription failed");
            broadcast_transcription_failed(state, chat_id, message_id, err.to_string()).await;
            return None;
        }
    };

    let transcript = sanitize_transcript(&raw_transcript);
    if transcript.is_empty() {
        broadcast_transcription_failed(
            state,
            chat_id,
            message_id,
            "No speech detected in audio",
        )
        .await;
        return None;
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_transcript_strips_speaker_and_control_tokens() {
        assert_eq!(
            sanitize_transcript("<|speaker:0|> Привет, как дела? <|end|>"),
            "Привет, как дела?"
        );
        assert_eq!(
            sanitize_transcript("<|lang:ru|><|speaker:1|>  Встреча в 18:00 <|speaker:0|> окей "),
            "Встреча в 18:00 окей"
        );
        assert_eq!(sanitize_transcript("<|speaker:0|>   <|end|>"), "");
        assert_eq!(sanitize_transcript("Обычный текст без тегов"), "Обычный текст без тегов");
    }
}
