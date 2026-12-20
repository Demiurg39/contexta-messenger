//! Message history, text messaging, multipart attachment/voice upload, and authenticated download.

use axum::extract::{Multipart, Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use contexta_common::{AttachmentDto, DeliveryStatus, MessageDto, MessageKind, ServerEvent};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ai::worker::AiJob;
use crate::auth::AuthUser;
use crate::chats;
use crate::error::ApiError;
use crate::state::AppState;

/// Default page size for `GET /api/v1/chats/{id}/messages`.
pub const DEFAULT_MESSAGES_LIMIT: u32 = 50;

/// Maximum page size for `GET /api/v1/chats/{id}/messages`.
pub const MAX_MESSAGES_LIMIT: u32 = 200;

/// Maximum accepted attachment size in bytes (25 MiB).
pub const MAX_ATTACHMENT_BYTES: usize = 25 * 1024 * 1024;

/// Query parameters for `GET /api/v1/chats/{id}/messages`.
#[derive(Debug, Clone, Deserialize)]
pub struct ListMessagesQuery {
    pub before_id: Option<Uuid>,
    pub limit: Option<u32>,
    pub thread_id: Option<Uuid>,
}

/// Request payload for `POST /api/v1/chats/{id}/messages`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SendMessageRequest {
    pub text: String,
    #[serde(alias = "reply_to_message_id")]
    pub reply_to_id: Option<Uuid>,
    pub thread_id: Option<Uuid>,
}

/// Request payload for `PATCH /api/v1/messages/{id}`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EditMessageRequest {
    #[serde(alias = "content")]
    pub text: String,
}

/// Request payload for `PATCH /api/v1/messages/{id}/thread`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateMessageThreadRequest {
    pub thread_id: Option<Uuid>,
}

/// Builds the messages and attachments sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/chats/{id}/messages",
            get(list_messages).post(send_message),
        )
        .route("/api/v1/chats/{id}/attachments", post(upload_attachment))
        .route("/api/v1/attachments/{id}", get(download_attachment))
        .route(
            "/api/v1/messages/{id}",
            patch(edit_message).delete(delete_message),
        )
        .route("/api/v1/messages/{id}/thread", patch(update_message_thread))
        .route(
            "/api/v1/messages/{id}/transcribe",
            post(request_transcription),
        )
}

/// Parses a PostgreSQL `messages.kind` string into [`MessageKind`].
pub fn parse_message_kind(raw: &str) -> Result<MessageKind, ApiError> {
    match raw {
        "text" => Ok(MessageKind::Text),
        "voice" => Ok(MessageKind::Voice),
        "image" => Ok(MessageKind::Image),
        "video" => Ok(MessageKind::Video),
        "file" => Ok(MessageKind::File),
        "system" => Ok(MessageKind::System),
        other => Err(ApiError::internal(format!("unknown message kind: {other}"))),
    }
}

/// Converts a [`MessageKind`] to its PostgreSQL enum string representation.
pub fn message_kind_to_str(kind: MessageKind) -> &'static str {
    match kind {
        MessageKind::Text => "text",
        MessageKind::Voice => "voice",
        MessageKind::Image => "image",
        MessageKind::Video => "video",
        MessageKind::File => "file",
        MessageKind::System => "system",
    }
}

/// Parses a PostgreSQL `messages.delivery_status` string into [`DeliveryStatus`].
pub fn parse_delivery_status(raw: &str) -> Result<DeliveryStatus, ApiError> {
    match raw {
        "sending" => Ok(DeliveryStatus::Sending),
        "sent" => Ok(DeliveryStatus::Sent),
        "delivered" => Ok(DeliveryStatus::Delivered),
        "read" => Ok(DeliveryStatus::Read),
        "failed" => Ok(DeliveryStatus::Failed),
        other => Err(ApiError::internal(format!(
            "unknown delivery status: {other}"
        ))),
    }
}

/// Infers an attachment [`MessageKind`] from an optional explicit `kind` field or MIME type.
pub fn resolve_attachment_kind(
    explicit: Option<&str>,
    mime_type: &str,
) -> Result<MessageKind, ApiError> {
    if let Some(raw) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return match raw.to_ascii_lowercase().as_str() {
            "voice" => Ok(MessageKind::Voice),
            "image" => Ok(MessageKind::Image),
            "video" => Ok(MessageKind::Video),
            "file" => Ok(MessageKind::File),
            _ => Err(ApiError::validation(
                "attachment kind must be one of: voice, image, video, file",
            )),
        };
    }

    let lower_mime = mime_type.trim().to_ascii_lowercase();
    if lower_mime.starts_with("audio/") {
        Ok(MessageKind::Voice)
    } else if lower_mime.starts_with("image/") {
        Ok(MessageKind::Image)
    } else if lower_mime.starts_with("video/") {
        Ok(MessageKind::Video)
    } else {
        Ok(MessageKind::File)
    }
}

/// Sanitizes an uploaded filename for safe `Content-Disposition` headers.
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    base.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .collect::<String>()
        .trim()
        .trim_start_matches('.')
        .to_owned()
}

/// Constructs an [`AttachmentDto`] from nullable message columns when `attachment_url` is set.
pub fn build_attachment_dto(
    url: Option<String>,
    mime_type: Option<String>,
    file_name: Option<String>,
    size_bytes: Option<i64>,
    duration_ms: Option<i32>,
) -> Option<AttachmentDto> {
    let url = url?;
    Some(AttachmentDto {
        url,
        mime_type: mime_type.unwrap_or_else(|| "application/octet-stream".to_owned()),
        file_name,
        size_bytes: u64::try_from(size_bytes.unwrap_or(0)).unwrap_or(0),
        duration_ms: duration_ms.and_then(|d| u32::try_from(d).ok()),
    })
}

/// Fetches a single [`MessageDto`] by ID (used by AI workers before broadcasting updates).
pub async fn fetch_message_dto(
    db: &sqlx::PgPool,
    message_id: Uuid,
) -> Result<Option<MessageDto>, ApiError> {
    let row = sqlx::query!(
        r#"
        SELECT
            id,
            chat_id,
            sender_id,
            thread_id,
            reply_to_id,
            kind,
            text,
            transcript,
            sent_by_twin,
            delivery_status,
            attachment_url,
            attachment_mime,
            attachment_name,
            attachment_size,
            attachment_duration_ms,
            created_at,
            edited_at
        FROM messages
        WHERE id = $1
        "#,
        message_id
    )
    .fetch_optional(db)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    Ok(Some(MessageDto {
        id: row.id,
        chat_id: row.chat_id,
        sender_id: row.sender_id,
        thread_id: row.thread_id,
        reply_to_id: row.reply_to_id,
        kind: parse_message_kind(&row.kind)?,
        text: row.text,
        transcript: row.transcript,
        sent_by_twin: row.sent_by_twin,
        delivery_status: parse_delivery_status(&row.delivery_status)?,
        attachment: build_attachment_dto(
            row.attachment_url,
            row.attachment_mime,
            row.attachment_name,
            row.attachment_size,
            row.attachment_duration_ms,
        ),
        created_at: row.created_at,
        edited_at: row.edited_at,
    }))
}

async fn list_messages(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
    Query(query): Query<ListMessagesQuery>,
) -> Result<Json<Vec<MessageDto>>, ApiError> {
    let cleared_at = chats::ensure_chat_member(&state.db, chat_id, auth.user_id).await?;

    let limit = query.limit.unwrap_or(DEFAULT_MESSAGES_LIMIT);
    if limit == 0 || limit > MAX_MESSAGES_LIMIT {
        return Err(ApiError::validation(format!(
            "limit must be between 1 and {MAX_MESSAGES_LIMIT}"
        )));
    }
    let limit_i64 = i64::from(limit);

    let cursor = match query.before_id {
        Some(before_id) => {
            let row = sqlx::query!(
                r#"
                SELECT created_at, id
                FROM messages
                WHERE id = $1 AND chat_id = $2
                "#,
                before_id,
                chat_id
            )
            .fetch_optional(&state.db)
            .await?
            .ok_or_else(|| ApiError::not_found("cursor message before_id not found"))?;
            Some((row.created_at, row.id))
        }
        None => None,
    };

    let (cursor_created_at, cursor_id) = match cursor {
        Some((ts, id)) => (Some(ts), Some(id)),
        None => (None, None),
    };

    let rows = sqlx::query!(
        r#"
        SELECT
            id,
            chat_id,
            sender_id,
            thread_id,
            reply_to_id,
            kind,
            text,
            transcript,
            sent_by_twin,
            delivery_status,
            attachment_url,
            attachment_mime,
            attachment_name,
            attachment_size,
            attachment_duration_ms,
            created_at,
            edited_at
        FROM messages
        WHERE chat_id = $1
          AND deleted_at IS NULL
          AND ($2::timestamptz IS NULL OR created_at > $2)
          AND ($3::uuid IS NULL OR thread_id = $3)
          AND (
              $4::timestamptz IS NULL
              OR created_at < $4
              OR (created_at = $4 AND id < $5::uuid)
          )
        ORDER BY created_at DESC, id DESC
        LIMIT $6
        "#,
        chat_id,
        cleared_at,
        query.thread_id,
        cursor_created_at,
        cursor_id,
        limit_i64
    )
    .fetch_all(&state.db)
    .await?;

    let mut messages = Vec::with_capacity(rows.len());
    for row in rows {
        messages.push(MessageDto {
            id: row.id,
            chat_id: row.chat_id,
            sender_id: row.sender_id,
            thread_id: row.thread_id,
            reply_to_id: row.reply_to_id,
            kind: parse_message_kind(&row.kind)?,
            text: row.text,
            transcript: row.transcript,
            sent_by_twin: row.sent_by_twin,
            delivery_status: parse_delivery_status(&row.delivery_status)?,
            attachment: build_attachment_dto(
                row.attachment_url,
                row.attachment_mime,
                row.attachment_name,
                row.attachment_size,
                row.attachment_duration_ms,
            ),
            created_at: row.created_at,
            edited_at: row.edited_at,
        });
    }

    Ok(Json(messages))
}

/// Rejects sending messages in a direct chat if either participant has blocked the other.
async fn ensure_not_blocked_in_direct_chat(
    db: &sqlx::PgPool,
    chat_id: Uuid,
    sender_id: Uuid,
) -> Result<(), ApiError> {
    let is_blocked = sqlx::query_scalar!(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM chats c
            INNER JOIN chat_members cm ON cm.chat_id = c.id AND cm.user_id <> $2
            INNER JOIN blocked_users b
                ON (b.blocker_id = $2 AND b.blocked_id = cm.user_id)
                OR (b.blocker_id = cm.user_id AND b.blocked_id = $2)
            WHERE c.id = $1
              AND c.kind = 'direct'
        ) AS "exists!"
        "#,
        chat_id,
        sender_id
    )
    .fetch_one(db)
    .await?;

    if is_blocked {
        return Err(ApiError::forbidden(
            "messaging is disabled because a user is blocked in this chat",
        ));
    }
    Ok(())
}

async fn send_message(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
    Json(payload): Json<SendMessageRequest>,
) -> Result<(StatusCode, Json<MessageDto>), ApiError> {
    let _ = chats::ensure_chat_member(&state.db, chat_id, auth.user_id).await?;
    ensure_not_blocked_in_direct_chat(&state.db, chat_id, auth.user_id).await?;

    let text = payload.text.trim().to_owned();
    if text.is_empty() {
        return Err(ApiError::validation("message text cannot be empty"));
    }

    if let Some(reply_to_id) = payload.reply_to_id {
        let reply_exists = sqlx::query_scalar!(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM messages
                WHERE id = $1 AND chat_id = $2 AND deleted_at IS NULL
            ) AS "exists!"
            "#,
            reply_to_id,
            chat_id
        )
        .fetch_one(&state.db)
        .await?;
        if !reply_exists {
            return Err(ApiError::not_found(
                "replied-to message not found in this chat",
            ));
        }
    }

    let mut tx = state.db.begin().await?;
    let row = sqlx::query!(
        r#"
        INSERT INTO messages (
            chat_id,
            sender_id,
            thread_id,
            reply_to_id,
            kind,
            text,
            delivery_status
        )
        VALUES ($1, $2, $3, $4, 'text', $5, 'sent')
        RETURNING
            id,
            chat_id,
            sender_id,
            thread_id,
            reply_to_id,
            kind,
            text,
            transcript,
            sent_by_twin,
            delivery_status,
            created_at,
            edited_at
        "#,
        chat_id,
        auth.user_id,
        payload.thread_id,
        payload.reply_to_id,
        text
    )
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query!(
        r#"
        UPDATE chat_members
        SET last_read_message_id = $1,
            needs_owner_message_id = NULL,
            needs_owner_reason = NULL,
            needs_owner_at = NULL
        WHERE chat_id = $2 AND user_id = $3
        "#,
        row.id,
        chat_id,
        auth.user_id
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query!(
        r#"
        UPDATE chats
        SET updated_at = NOW()
        WHERE id = $1
        "#,
        chat_id
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    let _ = crate::users::touch_last_seen(&state.db, auth.user_id).await;

    let dto = MessageDto {
        id: row.id,
        chat_id: row.chat_id,
        sender_id: row.sender_id,
        thread_id: row.thread_id,
        reply_to_id: row.reply_to_id,
        kind: parse_message_kind(&row.kind)?,
        text: row.text,
        transcript: row.transcript,
        sent_by_twin: row.sent_by_twin,
        delivery_status: parse_delivery_status(&row.delivery_status)?,
        attachment: None,
        created_at: row.created_at,
        edited_at: row.edited_at,
    };

    let members = chats::chat_member_ids(&state.db, chat_id).await?;
    state
        .ws
        .broadcast_to_users(
            &members,
            ServerEvent::MessageReceived {
                message: dto.clone(),
            },
        )
        .await;

    state.enqueue_ai_job(AiJob::ProcessMessage {
        message_id: dto.id,
        chat_id,
        sender_id: auth.user_id,
    });

    Ok((StatusCode::CREATED, Json(dto)))
}

async fn upload_attachment(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<MessageDto>), ApiError> {
    let _ = chats::ensure_chat_member(&state.db, chat_id, auth.user_id).await?;
    ensure_not_blocked_in_direct_chat(&state.db, chat_id, auth.user_id).await?;

    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_name: Option<String> = None;
    let mut mime_type: Option<String> = None;
    let mut explicit_kind: Option<String> = None;
    let mut caption: Option<String> = None;
    let mut duration_ms: Option<i32> = None;
    let mut reply_to_id: Option<Uuid> = None;
    let mut thread_id: Option<Uuid> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| ApiError::validation(format!("invalid multipart payload: {err}")))?
    {
        let field_name = field.name().unwrap_or_default().to_owned();
        match field_name.as_str() {
            "file" => {
                file_name = field
                    .file_name()
                    .map(sanitize_filename)
                    .filter(|s| !s.is_empty());
                mime_type = field.content_type().map(ToOwned::to_owned);
                let data = field
                    .bytes()
                    .await
                    .map_err(|err| ApiError::validation(format!("failed reading file: {err}")))?;
                if data.len() > MAX_ATTACHMENT_BYTES {
                    return Err(ApiError::validation(
                        "attachment exceeds maximum size of 25 MiB",
                    ));
                }
                file_bytes = Some(data.to_vec());
            }
            "kind" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| ApiError::validation(format!("invalid kind field: {err}")))?;
                explicit_kind = Some(text);
            }
            "text" | "caption" => {
                let text = field
                    .text()
                    .await
                    .map_err(|err| ApiError::validation(format!("invalid text field: {err}")))?;
                let trimmed = text.trim().to_owned();
                if !trimmed.is_empty() {
                    caption = Some(trimmed);
                }
            }
            "duration_ms" => {
                let raw = field.text().await.map_err(|err| {
                    ApiError::validation(format!("invalid duration_ms field: {err}"))
                })?;
                let parsed = raw
                    .trim()
                    .parse::<i32>()
                    .map_err(|_| ApiError::validation("duration_ms must be a valid integer"))?;
                if parsed < 0 {
                    return Err(ApiError::validation("duration_ms must be non-negative"));
                }
                duration_ms = Some(parsed);
            }
            "reply_to_id" => {
                let raw = field.text().await.map_err(|err| {
                    ApiError::validation(format!("invalid reply_to_id field: {err}"))
                })?;
                if !raw.trim().is_empty() {
                    reply_to_id = Some(
                        Uuid::parse_str(raw.trim())
                            .map_err(|_| ApiError::validation("invalid reply_to_id UUID"))?,
                    );
                }
            }
            "thread_id" => {
                let raw = field.text().await.map_err(|err| {
                    ApiError::validation(format!("invalid thread_id field: {err}"))
                })?;
                if !raw.trim().is_empty() {
                    thread_id = Some(
                        Uuid::parse_str(raw.trim())
                            .map_err(|_| ApiError::validation("invalid thread_id UUID"))?,
                    );
                }
            }
            _ => {}
        }
    }

    let bytes = file_bytes.ok_or_else(|| ApiError::validation("missing 'file' multipart field"))?;
    if bytes.is_empty() {
        return Err(ApiError::validation("attachment file cannot be empty"));
    }

    let resolved_mime = mime_type.unwrap_or_else(|| "application/octet-stream".to_owned());
    let kind = resolve_attachment_kind(explicit_kind.as_deref(), &resolved_mime)?;
    let kind_str = message_kind_to_str(kind);
    let size_bytes = i64::try_from(bytes.len()).unwrap_or(i64::MAX);

    let attachment_id = Uuid::new_v4();
    let storage_key = format!("attachments/{chat_id}/{attachment_id}");
    let attachment_url = format!("/api/v1/attachments/{attachment_id}");

    state.storage.put(&storage_key, &bytes).await?;

    let mut tx = state.db.begin().await?;
    let row = sqlx::query!(
        r#"
        INSERT INTO messages (
            chat_id,
            sender_id,
            thread_id,
            reply_to_id,
            kind,
            text,
            delivery_status,
            attachment_url,
            attachment_mime,
            attachment_name,
            attachment_size,
            attachment_duration_ms
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'sent', $7, $8, $9, $10, $11)
        RETURNING
            id,
            chat_id,
            sender_id,
            thread_id,
            reply_to_id,
            kind,
            text,
            transcript,
            sent_by_twin,
            delivery_status,
            attachment_url,
            attachment_mime,
            attachment_name,
            attachment_size,
            attachment_duration_ms,
            created_at,
            edited_at
        "#,
        chat_id,
        auth.user_id,
        thread_id,
        reply_to_id,
        kind_str,
        caption,
        attachment_url,
        resolved_mime,
        file_name,
        size_bytes,
        duration_ms
    )
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query!(
        r#"
        INSERT INTO attachments (
            id,
            chat_id,
            uploader_id,
            message_id,
            storage_key,
            file_name,
            mime_type,
            size_bytes,
            duration_ms
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
        attachment_id,
        chat_id,
        auth.user_id,
        row.id,
        storage_key,
        row.attachment_name,
        resolved_mime,
        size_bytes,
        duration_ms
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query!(
        r#"
        UPDATE chat_members
        SET last_read_message_id = $1,
            needs_owner_message_id = NULL,
            needs_owner_reason = NULL,
            needs_owner_at = NULL
        WHERE chat_id = $2 AND user_id = $3
        "#,
        row.id,
        chat_id,
        auth.user_id
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query!(
        r#"
        UPDATE chats
        SET updated_at = NOW()
        WHERE id = $1
        "#,
        chat_id
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    let _ = crate::users::touch_last_seen(&state.db, auth.user_id).await;

    let dto = MessageDto {
        id: row.id,
        chat_id: row.chat_id,
        sender_id: row.sender_id,
        thread_id: row.thread_id,
        reply_to_id: row.reply_to_id,
        kind: parse_message_kind(&row.kind)?,
        text: row.text,
        transcript: row.transcript,
        sent_by_twin: row.sent_by_twin,
        delivery_status: parse_delivery_status(&row.delivery_status)?,
        attachment: build_attachment_dto(
            row.attachment_url,
            row.attachment_mime,
            row.attachment_name,
            row.attachment_size,
            row.attachment_duration_ms,
        ),
        created_at: row.created_at,
        edited_at: row.edited_at,
    };

    let members = chats::chat_member_ids(&state.db, chat_id).await?;
    state
        .ws
        .broadcast_to_users(
            &members,
            ServerEvent::MessageReceived {
                message: dto.clone(),
            },
        )
        .await;

    state.enqueue_ai_job(AiJob::ProcessMessage {
        message_id: dto.id,
        chat_id,
        sender_id: auth.user_id,
    });

    Ok((StatusCode::CREATED, Json(dto)))
}

async fn download_attachment(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(attachment_id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let meta = sqlx::query!(
        r#"
        SELECT chat_id, storage_key, file_name, mime_type
        FROM attachments
        WHERE id = $1
        "#,
        attachment_id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("attachment not found"))?;

    let _ = chats::ensure_chat_member(&state.db, meta.chat_id, auth.user_id).await?;
    let bytes = state.storage.get(&meta.storage_key).await?;

    let mut response = (StatusCode::OK, bytes).into_response();
    if let Ok(ct) = HeaderValue::from_str(&meta.mime_type) {
        response.headers_mut().insert(CONTENT_TYPE, ct);
    }
    if let Some(name) = meta
        .file_name
        .as_deref()
        .map(sanitize_filename)
        .filter(|s| !s.is_empty())
    {
        let disposition = format!("inline; filename=\"{name}\"");
        if let Ok(hv) = HeaderValue::from_str(&disposition) {
            response.headers_mut().insert(CONTENT_DISPOSITION, hv);
        }
    }

    Ok(response)
}

async fn request_transcription(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(message_id): Path<Uuid>,
) -> Result<(StatusCode, Json<MessageDto>), ApiError> {
    let dto = fetch_message_dto(&state.db, message_id)
        .await?
        .ok_or_else(|| ApiError::not_found("message not found"))?;

    let _ = chats::ensure_chat_member(&state.db, dto.chat_id, auth.user_id).await?;

    if dto.kind != MessageKind::Voice {
        return Err(ApiError::validation(
            "transcription is only supported for voice messages",
        ));
    }

    state.enqueue_ai_job(AiJob::TranscribeVoice {
        message_id: dto.id,
        chat_id: dto.chat_id,
    });

    Ok((StatusCode::ACCEPTED, Json(dto)))
}

async fn edit_message(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(message_id): Path<Uuid>,
    Json(payload): Json<EditMessageRequest>,
) -> Result<Json<MessageDto>, ApiError> {
    let text = payload.text.trim().to_owned();
    if text.is_empty() {
        return Err(ApiError::validation("message text cannot be empty"));
    }

    let existing = sqlx::query!(
        r#"
        SELECT chat_id, sender_id, kind
        FROM messages
        WHERE id = $1 AND deleted_at IS NULL
        "#,
        message_id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("message not found"))?;

    let _ = chats::ensure_chat_member(&state.db, existing.chat_id, auth.user_id).await?;
    if existing.sender_id != auth.user_id {
        return Err(ApiError::unauthorized(
            "only the message author can edit this message",
        ));
    }
    if existing.kind != "text" {
        return Err(ApiError::validation("only text messages can be edited"));
    }

    sqlx::query!(
        r#"
        UPDATE messages
        SET text = $1, edited_at = NOW()
        WHERE id = $2
        "#,
        text,
        message_id
    )
    .execute(&state.db)
    .await?;

    let dto = fetch_message_dto(&state.db, message_id)
        .await?
        .ok_or_else(|| ApiError::not_found("message not found"))?;

    let members = chats::chat_member_ids(&state.db, dto.chat_id).await?;
    state
        .ws
        .broadcast_to_users(
            &members,
            ServerEvent::MessageUpdated {
                message: dto.clone(),
            },
        )
        .await;

    Ok(Json(dto))
}

/// Recalculates live non-deleted message count for `thread_id`; deletes the thread row if 0
/// messages remain so no ghost empty threads survive unlink or delete operations.
async fn prune_or_sync_thread_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    thread_id: Uuid,
) -> Result<(), sqlx::Error> {
    let stats = sqlx::query!(
        r#"
        SELECT
            COUNT(*) AS "count!",
            MAX(created_at) AS last_message_at
        FROM messages
        WHERE thread_id = $1
          AND deleted_at IS NULL
        "#,
        thread_id
    )
    .fetch_one(&mut **tx)
    .await?;

    if stats.count == 0 {
        sqlx::query!("DELETE FROM threads WHERE id = $1", thread_id)
            .execute(&mut **tx)
            .await?;
    } else {
        let count_i32 = i32::try_from(stats.count).unwrap_or(i32::MAX);
        sqlx::query!(
            r#"
            UPDATE threads
            SET message_count = $2,
                last_message_at = COALESCE($3, last_message_at),
                updated_at = NOW()
            WHERE id = $1
            "#,
            thread_id,
            count_i32,
            stats.last_message_at
        )
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn delete_message(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(message_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let existing = sqlx::query!(
        r#"
        SELECT chat_id, sender_id, thread_id
        FROM messages
        WHERE id = $1 AND deleted_at IS NULL
        "#,
        message_id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("message not found"))?;

    let _ = chats::ensure_chat_member(&state.db, existing.chat_id, auth.user_id).await?;
    if existing.sender_id != auth.user_id {
        return Err(ApiError::unauthorized(
            "only the message author can delete this message",
        ));
    }

    let mut tx = state.db.begin().await?;
    sqlx::query!(
        r#"
        UPDATE messages
        SET deleted_at = NOW()
        WHERE id = $1
        "#,
        message_id
    )
    .execute(&mut *tx)
    .await?;

    if let Some(thread_id) = existing.thread_id {
        prune_or_sync_thread_tx(&mut tx, thread_id).await?;
    }

    sqlx::query!(
        r#"
        UPDATE chats
        SET updated_at = NOW()
        WHERE id = $1
        "#,
        existing.chat_id
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let members = chats::chat_member_ids(&state.db, existing.chat_id).await?;
    state
        .ws
        .broadcast_to_users(
            &members,
            ServerEvent::MessageDeleted {
                chat_id: existing.chat_id,
                message_id,
            },
        )
        .await;

    Ok(StatusCode::NO_CONTENT)
}

async fn update_message_thread(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(message_id): Path<Uuid>,
    Json(payload): Json<UpdateMessageThreadRequest>,
) -> Result<Json<MessageDto>, ApiError> {
    let existing = sqlx::query!(
        r#"
        SELECT chat_id, thread_id
        FROM messages
        WHERE id = $1 AND deleted_at IS NULL
        "#,
        message_id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("message not found"))?;

    let _ = chats::ensure_chat_member(&state.db, existing.chat_id, auth.user_id).await?;

    if let Some(target_thread_id) = payload.thread_id {
        let valid_thread = sqlx::query_scalar!(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM threads
                WHERE id = $1 AND chat_id = $2
            ) AS "exists!"
            "#,
            target_thread_id,
            existing.chat_id
        )
        .fetch_one(&state.db)
        .await?;
        if !valid_thread {
            return Err(ApiError::not_found("thread not found in this chat"));
        }
    }

    let mut tx = state.db.begin().await?;
    sqlx::query!(
        r#"
        UPDATE messages
        SET thread_id = $1
        WHERE id = $2
        "#,
        payload.thread_id,
        message_id
    )
    .execute(&mut *tx)
    .await?;

    if existing.thread_id != payload.thread_id {
        if let Some(old_tid) = existing.thread_id {
            prune_or_sync_thread_tx(&mut tx, old_tid).await?;
        }
        if let Some(new_tid) = payload.thread_id {
            prune_or_sync_thread_tx(&mut tx, new_tid).await?;
        }
    }
    tx.commit().await?;

    let dto = fetch_message_dto(&state.db, message_id)
        .await?
        .ok_or_else(|| ApiError::not_found("message not found"))?;

    let members = chats::chat_member_ids(&state.db, dto.chat_id).await?;
    state
        .ws
        .broadcast_to_users(
            &members,
            ServerEvent::MessageUpdated {
                message: dto.clone(),
            },
        )
        .await;

    Ok(Json(dto))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_attachment_kind_from_explicit_or_mime() {
        assert_eq!(
            resolve_attachment_kind(Some("voice"), "application/octet-stream").unwrap(),
            MessageKind::Voice
        );
        assert_eq!(
            resolve_attachment_kind(None, "audio/ogg").unwrap(),
            MessageKind::Voice
        );
        assert_eq!(
            resolve_attachment_kind(None, "image/png").unwrap(),
            MessageKind::Image
        );
        assert_eq!(
            resolve_attachment_kind(None, "video/mp4").unwrap(),
            MessageKind::Video
        );
        assert_eq!(
            resolve_attachment_kind(None, "application/pdf").unwrap(),
            MessageKind::File
        );
        assert!(resolve_attachment_kind(Some("system"), "text/plain").is_err());
    }

    #[test]
    fn sanitizes_filenames_for_headers() {
        assert_eq!(sanitize_filename("voice_note-01.ogg"), "voice_note-01.ogg");
        assert_eq!(
            sanitize_filename("../../evil\";\r\nname.pdf"),
            "evilname.pdf"
        );
    }

    #[test]
    fn send_and_edit_requests_accept_stage_c_aliases() {
        let reply_id = Uuid::new_v4();
        let send: SendMessageRequest = serde_json::from_value(serde_json::json!({
            "text": "Ответ",
            "reply_to_message_id": reply_id
        }))
        .expect("deserialize SendMessageRequest with reply_to_message_id");
        assert_eq!(send.reply_to_id, Some(reply_id));

        let edit: EditMessageRequest = serde_json::from_value(serde_json::json!({
            "content": "Исправленный текст"
        }))
        .expect("deserialize EditMessageRequest with content alias");
        assert_eq!(edit.text, "Исправленный текст");
    }
}
