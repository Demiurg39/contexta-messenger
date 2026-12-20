//! Chat lifecycle, summaries, dynamic chat info tabs, bulk digital twin toggle, and history management.

use std::collections::HashSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use contexta_common::{
    AttachmentDto, ChatCatchupDto, ChatInfoDto, ChatKind, ChatMemberInfoDto, ChatSummary,
    MemoryItemDto, MemoryKind, MemoryVisibility, ServerEvent, SharedLinkDto, ThreadDto,
    VoiceMessageInfoDto,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;
use crate::users;
use crate::ws::WsHub;

/// Request payload for `POST /api/v1/chats`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateChatRequest {
    pub kind: ChatKind,
    pub member_ids: Vec<Uuid>,
    pub title: Option<String>,
    pub description: Option<String>,
}

/// Request payload for `POST /api/v1/chats/twin`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BulkTwinToggleRequest {
    pub chat_ids: Vec<Uuid>,
    pub enabled: bool,
}

/// Response payload for `POST /api/v1/chats/twin`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct BulkTwinToggleResponse {
    pub updated: u64,
}

/// Builds the `/api/v1/chats` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/chats", get(list_chats).post(create_chat))
        .route("/api/v1/chats/twin", post(bulk_toggle_twin))
        .route("/api/v1/chats/{id}", delete(delete_chat))
        .route("/api/v1/chats/{id}/info", get(get_chat_info))
        .route("/api/v1/chats/{id}/threads", get(list_chat_threads))
        .route("/api/v1/chats/{id}/catchup", post(catchup_chat))
        .route(
            "/api/v1/chats/{id}/handoff/dismiss",
            post(dismiss_chat_handoff),
        )
        .route("/api/v1/chats/{id}/history", delete(clear_chat_history))
}

/// Verifies that `user_id` is a member of `chat_id` and returns their `history_cleared_at` cutoff.
pub async fn ensure_chat_member(
    db: &PgPool,
    chat_id: Uuid,
    user_id: Uuid,
) -> Result<Option<DateTime<Utc>>, ApiError> {
    let row = sqlx::query!(
        r#"
        SELECT history_cleared_at
        FROM chat_members
        WHERE chat_id = $1 AND user_id = $2
        "#,
        chat_id,
        user_id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::not_found("chat not found"))?;

    Ok(row.history_cleared_at)
}

/// Returns all user IDs currently belonging to `chat_id`.
pub async fn chat_member_ids(db: &PgPool, chat_id: Uuid) -> Result<Vec<Uuid>, ApiError> {
    let rows = sqlx::query!(
        r#"
        SELECT user_id
        FROM chat_members
        WHERE chat_id = $1
        "#,
        chat_id
    )
    .fetch_all(db)
    .await?;

    Ok(rows.into_iter().map(|r| r.user_id).collect())
}

/// Parses a database `chats.kind` string into [`ChatKind`].
pub fn parse_chat_kind(raw: &str) -> Result<ChatKind, ApiError> {
    match raw {
        "direct" => Ok(ChatKind::Direct),
        "group" => Ok(ChatKind::Group),
        other => Err(ApiError::internal(format!("unknown chat kind: {other}"))),
    }
}

/// Parses a database `chat_memories.kind` string into [`MemoryKind`].
pub fn parse_memory_kind(raw: &str) -> Result<MemoryKind, ApiError> {
    match raw {
        "decision" => Ok(MemoryKind::Decision),
        "task" => Ok(MemoryKind::Task),
        "agreement" => Ok(MemoryKind::Agreement),
        "fact" => Ok(MemoryKind::Fact),
        "deadline" => Ok(MemoryKind::Deadline),
        other => Err(ApiError::internal(format!("unknown memory kind: {other}"))),
    }
}

/// Extracts `http://` and `https://` URLs from free-form message text.
pub fn extract_urls_from_text(text: &str) -> Vec<String> {
    let mut urls = Vec::new();
    for token in text.split_whitespace() {
        let cleaned = token
            .trim_start_matches(['(', '[', '{', '<', '"', '\''])
            .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}', '>', '"', '\'']);
        if (cleaned.starts_with("https://") || cleaned.starts_with("http://"))
            && cleaned.len() > 8
            && !urls.iter().any(|existing| existing == cleaned)
        {
            urls.push(cleaned.to_owned());
        }
    }
    urls
}

fn format_voice_preview(transcript: Option<String>) -> String {
    match transcript
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
    {
        Some(tr) => {
            let clipped: String = tr.chars().take(40).collect();
            if tr.chars().count() > 40 {
                format!("🎤 {clipped}…")
            } else {
                format!("🎤 {clipped}")
            }
        }
        None => "🎤 Голосовое сообщение".to_owned(),
    }
}

fn message_preview(
    kind: &str,
    text: Option<String>,
    transcript: Option<String>,
    attachment_name: Option<String>,
) -> Option<String> {
    if kind == "voice" {
        return Some(format_voice_preview(transcript));
    }
    if let Some(t) = text.filter(|s| !s.trim().is_empty()) {
        return Some(t);
    }
    if let Some(tr) = transcript.filter(|s| !s.trim().is_empty()) {
        return Some(tr);
    }
    match kind {
        "image" => Some("[Photo]".to_owned()),
        "video" => Some("[Video]".to_owned()),
        "file" => Some(
            attachment_name
                .map(|name| format!("[File: {name}]"))
                .unwrap_or_else(|| "[File]".to_owned()),
        ),
        _ => None,
    }
}

/// Builds a [`ChatSummary`] from the perspective of `user_id`, enriching direct-chat peer presence.
pub async fn build_chat_summary(
    db: &PgPool,
    ws: &WsHub,
    user_id: Uuid,
    chat_id: Uuid,
) -> Result<ChatSummary, ApiError> {
    let row = sqlx::query!(
        r#"
        SELECT
            c.id,
            c.kind,
            c.title,
            c.avatar_url,
            cm.twin_enabled,
            cm.muted_until,
            cm.is_archived,
            cm.last_read_message_id,
            cm.history_cleared_at,
            cm.needs_owner_message_id,
            cm.needs_owner_reason
        FROM chats c
        INNER JOIN chat_members cm
            ON cm.chat_id = c.id AND cm.user_id = $1
        WHERE c.id = $2
        "#,
        user_id,
        chat_id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::not_found("chat not found"))?;

    let kind = parse_chat_kind(&row.kind)?;
    let (title, avatar_url, is_online, last_seen_at, is_blocked) = if kind == ChatKind::Direct {
        let peer = sqlx::query!(
            r#"
            SELECT u.id, u.display_name, u.first_name, u.username, u.phone, u.avatar_url, u.last_seen_at
            FROM chat_members cm
            INNER JOIN users u ON u.id = cm.user_id
            WHERE cm.chat_id = $1 AND cm.user_id <> $2
            LIMIT 1
            "#,
            chat_id,
            user_id
        )
        .fetch_optional(db)
        .await?;

        match peer {
            Some(p) => {
                let resolved_title = p
                    .display_name
                    .or(p.first_name)
                    .or(p.username)
                    .unwrap_or(p.phone);
                let peer_online = ws.is_user_online(p.id).await;
                let blocked = sqlx::query_scalar!(
                    r#"
                    SELECT EXISTS(
                        SELECT 1
                        FROM blocked_users
                        WHERE (blocker_id = $1 AND blocked_id = $2)
                           OR (blocker_id = $2 AND blocked_id = $1)
                    ) AS "exists!"
                    "#,
                    user_id,
                    p.id
                )
                .fetch_one(db)
                .await?;
                (
                    resolved_title,
                    p.avatar_url,
                    peer_online,
                    p.last_seen_at,
                    blocked,
                )
            }
            None => (
                row.title.unwrap_or_else(|| "Direct Chat".to_owned()),
                row.avatar_url,
                false,
                None,
                false,
            ),
        }
    } else {
        (
            row.title.unwrap_or_else(|| "Untitled Group".to_owned()),
            row.avatar_url,
            false,
            None,
            false,
        )
    };

    let last_msg = sqlx::query!(
        r#"
        SELECT kind, text, transcript, attachment_name, created_at
        FROM messages
        WHERE chat_id = $1
          AND deleted_at IS NULL
          AND ($2::timestamptz IS NULL OR created_at > $2)
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        chat_id,
        row.history_cleared_at
    )
    .fetch_optional(db)
    .await?;

    let (last_message_preview, last_message_at) = match last_msg {
        Some(m) => (
            message_preview(&m.kind, m.text, m.transcript, m.attachment_name),
            Some(m.created_at),
        ),
        None => (None, None),
    };

    let last_read_at = match row.last_read_message_id {
        Some(last_read_id) => sqlx::query!(
            r#"
                SELECT created_at
                FROM messages
                WHERE id = $1 AND chat_id = $2
                "#,
            last_read_id,
            chat_id
        )
        .fetch_optional(db)
        .await?
        .map(|m| m.created_at),
        None => None,
    };

    let unread_row = sqlx::query!(
        r#"
        SELECT COUNT(*)::bigint AS "count!"
        FROM messages
        WHERE chat_id = $1
          AND deleted_at IS NULL
          AND sender_id <> $2
          AND ($3::timestamptz IS NULL OR created_at > $3)
          AND ($4::timestamptz IS NULL OR created_at > $4)
        "#,
        chat_id,
        user_id,
        row.history_cleared_at,
        last_read_at
    )
    .fetch_one(db)
    .await?;

    let unread_count = u32::try_from(unread_row.count).unwrap_or(u32::MAX);
    let is_muted = row.muted_until.is_some_and(|until| until > Utc::now());

    Ok(ChatSummary {
        id: row.id,
        kind,
        title,
        avatar_url,
        last_message_preview,
        last_message_at,
        unread_count,
        twin_enabled: row.twin_enabled,
        is_muted,
        is_archived: row.is_archived,
        is_online,
        last_seen_at,
        needs_owner_reason: row.needs_owner_reason,
        needs_owner_message_id: row.needs_owner_message_id,
        is_blocked,
    })
}

async fn dismiss_chat_handoff(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let _ = ensure_chat_member(&state.db, chat_id, auth.user_id).await?;
    sqlx::query!(
        r#"
        UPDATE chat_members
        SET needs_owner_message_id = NULL,
            needs_owner_reason = NULL,
            needs_owner_at = NULL
        WHERE chat_id = $1 AND user_id = $2
        "#,
        chat_id,
        auth.user_id
    )
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_chats(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<ChatSummary>>, ApiError> {
    let _ = users::touch_last_seen(&state.db, auth.user_id).await;
    let rows = sqlx::query!(
        r#"
        SELECT c.id, c.updated_at
        FROM chats c
        INNER JOIN chat_members cm
            ON cm.chat_id = c.id AND cm.user_id = $1
        ORDER BY c.updated_at DESC
        "#,
        auth.user_id
    )
    .fetch_all(&state.db)
    .await?;

    let mut summaries_with_sort: Vec<(DateTime<Utc>, ChatSummary)> = Vec::with_capacity(rows.len());
    for row in rows {
        let summary = build_chat_summary(&state.db, &state.ws, auth.user_id, row.id).await?;
        let sort_ts = summary.last_message_at.unwrap_or(row.updated_at);
        summaries_with_sort.push((sort_ts, summary));
    }

    summaries_with_sort.sort_by_key(|a| std::cmp::Reverse(a.0));
    let summaries = summaries_with_sort.into_iter().map(|(_, s)| s).collect();
    Ok(Json(summaries))
}

async fn create_chat(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<CreateChatRequest>,
) -> Result<Json<ChatSummary>, ApiError> {
    let unique_peers: Vec<Uuid> = {
        let mut seen = HashSet::new();
        seen.insert(auth.user_id);
        payload
            .member_ids
            .into_iter()
            .filter(|id| seen.insert(*id))
            .collect()
    };

    match payload.kind {
        ChatKind::Direct => {
            if unique_peers.len() != 1 {
                return Err(ApiError::validation(
                    "direct chat requires exactly one peer member_id distinct from caller",
                ));
            }
            let peer_id = unique_peers[0];

            ensure_users_exist(&state.db, &[peer_id]).await?;

            // Idempotent lookup: return existing direct chat between caller and peer if present.
            let existing = sqlx::query!(
                r#"
                SELECT c.id
                FROM chats c
                INNER JOIN chat_members m1 ON m1.chat_id = c.id AND m1.user_id = $1
                INNER JOIN chat_members m2 ON m2.chat_id = c.id AND m2.user_id = $2
                WHERE c.kind = 'direct'
                LIMIT 1
                "#,
                auth.user_id,
                peer_id
            )
            .fetch_optional(&state.db)
            .await?;

            if let Some(row) = existing {
                let summary =
                    build_chat_summary(&state.db, &state.ws, auth.user_id, row.id).await?;
                return Ok(Json(summary));
            }

            let mut tx = state.db.begin().await?;
            let chat = sqlx::query!(
                r#"
                INSERT INTO chats (kind, created_by)
                VALUES ('direct', $1)
                RETURNING id
                "#,
                auth.user_id
            )
            .fetch_one(&mut *tx)
            .await?;

            for member_id in [auth.user_id, peer_id] {
                sqlx::query!(
                    r#"
                    INSERT INTO chat_members (chat_id, user_id, role)
                    VALUES ($1, $2, 'member')
                    "#,
                    chat.id,
                    member_id
                )
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;

            let summary = build_chat_summary(&state.db, &state.ws, auth.user_id, chat.id).await?;
            notify_chat_created(
                &state,
                chat.id,
                &[auth.user_id, peer_id],
                auth.user_id,
                &summary,
            )
            .await;
            Ok(Json(summary))
        }
        ChatKind::Group => {
            let title = payload
                .title
                .map(|t| t.trim().to_owned())
                .filter(|t| !t.is_empty())
                .ok_or_else(|| ApiError::validation("group chat title is required"))?;
            let description = payload
                .description
                .map(|d| d.trim().to_owned())
                .filter(|d| !d.is_empty());

            if !unique_peers.is_empty() {
                ensure_users_exist(&state.db, &unique_peers).await?;
            }

            let mut tx = state.db.begin().await?;
            let chat = sqlx::query!(
                r#"
                INSERT INTO chats (kind, title, description, created_by)
                VALUES ('group', $1, $2, $3)
                RETURNING id
                "#,
                title,
                description,
                auth.user_id
            )
            .fetch_one(&mut *tx)
            .await?;

            sqlx::query!(
                r#"
                INSERT INTO chat_members (chat_id, user_id, role)
                VALUES ($1, $2, 'owner')
                "#,
                chat.id,
                auth.user_id
            )
            .execute(&mut *tx)
            .await?;

            for peer_id in &unique_peers {
                sqlx::query!(
                    r#"
                    INSERT INTO chat_members (chat_id, user_id, role)
                    VALUES ($1, $2, 'member')
                    "#,
                    chat.id,
                    peer_id
                )
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;

            let summary = build_chat_summary(&state.db, &state.ws, auth.user_id, chat.id).await?;
            let mut all_members = Vec::with_capacity(unique_peers.len() + 1);
            all_members.push(auth.user_id);
            all_members.extend(unique_peers);
            notify_chat_created(&state, chat.id, &all_members, auth.user_id, &summary).await;
            Ok(Json(summary))
        }
    }
}

/// Broadcasts a per-member `ServerEvent::ChatCreated` via [`WsHub`] so both creator devices and
/// invited peers immediately receive the new chat with the correct localized direct-chat title.
async fn notify_chat_created(
    state: &AppState,
    chat_id: Uuid,
    member_ids: &[Uuid],
    creator_id: Uuid,
    creator_summary: &ChatSummary,
) {
    for &member_id in member_ids {
        let summary = if member_id == creator_id {
            creator_summary.clone()
        } else {
            match build_chat_summary(&state.db, &state.ws, member_id, chat_id).await {
                Ok(s) => s,
                Err(err) => {
                    tracing::warn!(%chat_id, %member_id, error = %err, "failed building ChatCreated summary for member");
                    continue;
                }
            }
        };
        state
            .ws
            .send_to_user(member_id, ServerEvent::ChatCreated { chat: summary })
            .await;
    }
}

async fn ensure_users_exist(db: &PgPool, user_ids: &[Uuid]) -> Result<(), ApiError> {
    let found = sqlx::query!(
        r#"
        SELECT COUNT(*)::bigint AS "count!"
        FROM users
        WHERE id = ANY($1)
        "#,
        user_ids
    )
    .fetch_one(db)
    .await?;

    if usize::try_from(found.count).unwrap_or(0) != user_ids.len() {
        return Err(ApiError::not_found("one or more target users do not exist"));
    }
    Ok(())
}

async fn get_chat_info(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
) -> Result<Json<ChatInfoDto>, ApiError> {
    let cleared_at = ensure_chat_member(&state.db, chat_id, auth.user_id).await?;
    let chat = build_chat_summary(&state.db, &state.ws, auth.user_id, chat_id).await?;

    let meta = sqlx::query!(
        r#"
        SELECT description
        FROM chats
        WHERE id = $1
        "#,
        chat_id
    )
    .fetch_one(&state.db)
    .await?;

    let member_rows = sqlx::query!(
        r#"
        SELECT
            cm.user_id,
            cm.role,
            COALESCE(u.display_name, u.first_name, u.username, u.phone) AS "display_name!",
            u.username,
            u.avatar_url,
            u.last_seen_at
        FROM chat_members cm
        INNER JOIN users u ON u.id = cm.user_id
        WHERE cm.chat_id = $1
        ORDER BY
            CASE cm.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 ELSE 2 END,
            COALESCE(u.display_name, u.first_name, u.phone) ASC
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await?;

    let mut members = Vec::with_capacity(member_rows.len());
    for m in member_rows {
        let is_online = state.ws.is_user_online(m.user_id).await;
        members.push(ChatMemberInfoDto {
            user_id: m.user_id,
            display_name: m.display_name,
            username: m.username,
            avatar_url: m.avatar_url,
            role: m.role,
            is_online,
            last_seen_at: m.last_seen_at,
        });
    }
    let member_count = u32::try_from(members.len()).unwrap_or(u32::MAX);

    let (peer_profile, shared_groups) = if chat.kind == ChatKind::Direct {
        fetch_peer_and_shared_groups(&state.db, &state.ws, chat_id, auth.user_id).await?
    } else {
        (None, Vec::new())
    };

    let memory_rows = sqlx::query!(
        r#"
        SELECT id, chat_id, source_message_id, kind, content, visibility, is_done, due_at, created_at
        FROM chat_memories
        WHERE chat_id = $1
        ORDER BY created_at DESC
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await?;

    let mut memories = Vec::with_capacity(memory_rows.len());
    for m in memory_rows {
        memories.push(MemoryItemDto {
            id: m.id,
            chat_id: m.chat_id,
            source_message_id: m.source_message_id,
            kind: parse_memory_kind(&m.kind)?,
            content: m.content,
            visibility: MemoryVisibility::from_str_lossy(&m.visibility),
            is_done: m.is_done,
            due_at: m.due_at,
            created_at: m.created_at,
        });
    }

    let attachment_rows = sqlx::query!(
        r#"
        SELECT
            m.id,
            m.sender_id,
            COALESCE(
                NULLIF(TRIM(u.display_name), ''),
                NULLIF(TRIM(u.first_name), ''),
                CASE WHEN NULLIF(TRIM(u.username), '') IS NOT NULL THEN '@' || TRIM(u.username) END,
                u.phone
            ) AS "sender_name!",
            m.kind,
            m.transcript,
            m.attachment_url,
            m.attachment_mime,
            m.attachment_name,
            m.attachment_size,
            m.attachment_duration_ms,
            m.created_at
        FROM messages m
        INNER JOIN users u ON u.id = m.sender_id
        WHERE m.chat_id = $1
          AND m.deleted_at IS NULL
          AND m.attachment_url IS NOT NULL
          AND ($2::timestamptz IS NULL OR m.created_at > $2)
        ORDER BY m.created_at DESC
        "#,
        chat_id,
        cleared_at
    )
    .fetch_all(&state.db)
    .await?;

    let mut media = Vec::new();
    let mut voices = Vec::new();
    let mut files = Vec::new();
    for row in attachment_rows {
        let Some(url) = row.attachment_url else {
            continue;
        };
        let mime_type = row
            .attachment_mime
            .unwrap_or_else(|| "application/octet-stream".to_owned());
        let size_bytes = u64::try_from(row.attachment_size.unwrap_or(0)).unwrap_or(0);
        let duration_ms = row
            .attachment_duration_ms
            .and_then(|d| u32::try_from(d).ok());

        match row.kind.as_str() {
            "image" | "video" => media.push(AttachmentDto {
                url,
                mime_type,
                file_name: row.attachment_name,
                size_bytes,
                duration_ms,
            }),
            "voice" => voices.push(VoiceMessageInfoDto {
                message_id: row.id,
                sender_id: row.sender_id,
                sender_name: row.sender_name,
                url,
                mime_type,
                duration_ms,
                size_bytes,
                transcript: row.transcript,
                created_at: row.created_at,
            }),
            _ => files.push(AttachmentDto {
                url,
                mime_type,
                file_name: row.attachment_name,
                size_bytes,
                duration_ms,
            }),
        }
    }

    let text_rows = sqlx::query!(
        r#"
        SELECT id, text, created_at
        FROM messages
        WHERE chat_id = $1
          AND deleted_at IS NULL
          AND text IS NOT NULL
          AND text ~* 'https?://'
          AND ($2::timestamptz IS NULL OR created_at > $2)
        ORDER BY created_at DESC
        LIMIT 200
        "#,
        chat_id,
        cleared_at
    )
    .fetch_all(&state.db)
    .await?;

    let mut links = Vec::new();
    for row in text_rows {
        if let Some(ref body) = row.text {
            for url in extract_urls_from_text(body) {
                links.push(SharedLinkDto {
                    message_id: row.id,
                    url,
                    title: None,
                    created_at: row.created_at,
                });
            }
        }
    }

    Ok(Json(ChatInfoDto {
        chat,
        peer_profile,
        description: meta.description,
        member_count,
        members,
        memories,
        media,
        voices,
        files,
        links,
        shared_groups,
    }))
}

async fn list_chat_threads(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
) -> Result<Json<Vec<ThreadDto>>, ApiError> {
    let _ = ensure_chat_member(&state.db, chat_id, auth.user_id).await?;

    let rows = sqlx::query!(
        r#"
        SELECT
            t.id,
            t.chat_id,
            t.title,
            t.summary,
            t.color_idx,
            COUNT(m.id)::INT AS "message_count!",
            MAX(m.created_at) AS last_message_at
        FROM threads t
        INNER JOIN messages m
            ON m.thread_id = t.id
           AND m.deleted_at IS NULL
        WHERE t.chat_id = $1
        GROUP BY t.id, t.chat_id, t.title, t.summary, t.color_idx, t.updated_at
        HAVING COUNT(m.id) > 0
        ORDER BY COALESCE(MAX(m.created_at), t.updated_at) DESC
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await?;

    let threads = rows
        .into_iter()
        .map(|r| ThreadDto {
            id: r.id,
            chat_id: r.chat_id,
            title: r.title,
            summary: r.summary,
            color_idx: u8::try_from(r.color_idx).unwrap_or(0),
            message_count: u32::try_from(r.message_count).unwrap_or(0),
            last_message_at: r.last_message_at,
        })
        .collect();

    Ok(Json(threads))
}

async fn fetch_peer_and_shared_groups(
    db: &PgPool,
    ws: &WsHub,
    chat_id: Uuid,
    user_id: Uuid,
) -> Result<(Option<contexta_common::UserProfile>, Vec<ChatSummary>), ApiError> {
    let peer = sqlx::query!(
        r#"
        SELECT user_id
        FROM chat_members
        WHERE chat_id = $1 AND user_id <> $2
        LIMIT 1
        "#,
        chat_id,
        user_id
    )
    .fetch_optional(db)
    .await?;

    let Some(peer_row) = peer else {
        return Ok((None, Vec::new()));
    };

    let peer_profile = users::fetch_user_profile(db, ws, peer_row.user_id).await?;

    let shared_group_rows = sqlx::query!(
        r#"
        SELECT c.id
        FROM chats c
        INNER JOIN chat_members m1 ON m1.chat_id = c.id AND m1.user_id = $1
        INNER JOIN chat_members m2 ON m2.chat_id = c.id AND m2.user_id = $2
        WHERE c.kind = 'group'
        ORDER BY c.updated_at DESC
        "#,
        user_id,
        peer_row.user_id
    )
    .fetch_all(db)
    .await?;

    let mut shared_groups = Vec::with_capacity(shared_group_rows.len());
    for g in shared_group_rows {
        shared_groups.push(build_chat_summary(db, ws, user_id, g.id).await?);
    }

    Ok((Some(peer_profile), shared_groups))
}

async fn bulk_toggle_twin(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<BulkTwinToggleRequest>,
) -> Result<Json<BulkTwinToggleResponse>, ApiError> {
    if payload.chat_ids.is_empty() {
        return Err(ApiError::validation(
            "chat_ids must contain at least one chat ID",
        ));
    }

    let result = sqlx::query!(
        r#"
        UPDATE chat_members
        SET twin_enabled = $1
        WHERE user_id = $2 AND chat_id = ANY($3)
        "#,
        payload.enabled,
        auth.user_id,
        &payload.chat_ids
    )
    .execute(&state.db)
    .await?;

    Ok(Json(BulkTwinToggleResponse {
        updated: result.rows_affected(),
    }))
}

async fn clear_chat_history(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let _ = ensure_chat_member(&state.db, chat_id, auth.user_id).await?;

    sqlx::query!(
        r#"
        UPDATE chat_members
        SET history_cleared_at = NOW()
        WHERE chat_id = $1 AND user_id = $2
        "#,
        chat_id,
        auth.user_id
    )
    .execute(&state.db)
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

async fn delete_chat(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let _ = ensure_chat_member(&state.db, chat_id, auth.user_id).await?;

    let mut tx = state.db.begin().await?;
    sqlx::query!(
        r#"
        DELETE FROM chat_members
        WHERE chat_id = $1 AND user_id = $2
        "#,
        chat_id,
        auth.user_id
    )
    .execute(&mut *tx)
    .await?;

    let remaining = sqlx::query!(
        r#"
        SELECT COUNT(*)::bigint AS "count!"
        FROM chat_members
        WHERE chat_id = $1
        "#,
        chat_id
    )
    .fetch_one(&mut *tx)
    .await?;

    if remaining.count == 0 {
        sqlx::query!(
            r#"
            DELETE FROM chats
            WHERE id = $1
            "#,
            chat_id
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}

const CATCHUP_SYSTEM_PROMPT: &str = "Summarize the recent unread or latest chat messages into 2-3 concise bullet points.\n\
CRITICAL RULES:\n\
- Respond ONLY with strict JSON: {\"bullets\": [\"...\", \"...\"]}.\n\
- Output 2 to 3 short, concrete bullet strings (or 1 bullet if there is only a single topic).\n\
- STRICT SINGLE-LANGUAGE PURITY: Write 100% in the primary language of the chat messages (pure, natural Russian Cyrillic for Russian chats; pure English for English chats). NEVER mix English words (such as \"despite\", \"update\", \"meeting\", \"deadline\", \"follow-up\") or untranslated foreign terms into Russian bullets.\n\
- Focus on decisions, plans, questions awaiting a reply, and key updates.\n\
- NEVER include raw UUIDs or database identifiers, and NEVER invent facts not present in the messages.";

/// Parses `{"bullets": [...]}` returned by the LLM into 1–3 cleaned bullet points.
pub fn parse_catchup_bullets(value: &serde_json::Value) -> Vec<String> {
    let arr = value
        .get("bullets")
        .and_then(|v| v.as_array())
        .or_else(|| value.as_array());
    let Some(items) = arr else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| item.as_str())
        .map(|s| {
            s.trim()
                .trim_start_matches(['•', '-', '*', ' '])
                .trim()
                .to_owned()
        })
        .filter(|s| !s.is_empty())
        .take(3)
        .collect()
}

/// Deterministic fallback catch-up summary when AI is disabled or temporarily unavailable.
pub fn fallback_catchup_bullets(messages: &[(String, String)], threads: &[String]) -> Vec<String> {
    let mut bullets = Vec::new();
    if !threads.is_empty() {
        let joined = threads
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        bullets.push(format!("Активные темы: {joined}"));
    }
    for (sender, body) in messages.iter().rev().take(2).rev() {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            continue;
        }
        let clipped: String = trimmed.chars().take(120).collect();
        let suffix = if trimmed.chars().count() > 120 {
            "…"
        } else {
            ""
        };
        bullets.push(format!("{sender}: {clipped}{suffix}"));
        if bullets.len() >= 3 {
            break;
        }
    }
    bullets
}

async fn catchup_chat(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
) -> Result<Json<ChatCatchupDto>, ApiError> {
    let cleared_at = ensure_chat_member(&state.db, chat_id, auth.user_id).await?;

    let member = sqlx::query!(
        r#"
        SELECT last_read_message_id
        FROM chat_members
        WHERE chat_id = $1 AND user_id = $2
        "#,
        chat_id,
        auth.user_id
    )
    .fetch_one(&state.db)
    .await?;

    let last_read_ts = match member.last_read_message_id {
        Some(last_id) => {
            sqlx::query_scalar!(
                r#"
            SELECT created_at
            FROM messages
            WHERE id = $1 AND chat_id = $2
            "#,
                last_id,
                chat_id
            )
            .fetch_optional(&state.db)
            .await?
        }
        None => None,
    };

    // Fetch up to 30 unread messages first; if none are unread, summarize up to 20 most recent messages.
    let unread_rows = if let Some(since) = last_read_ts {
        sqlx::query!(
            r#"
            SELECT
                m.text,
                m.transcript,
                m.created_at,
                COALESCE(
                    NULLIF(TRIM(u.display_name), ''),
                    NULLIF(TRIM(u.first_name), ''),
                    CASE WHEN NULLIF(TRIM(u.username), '') IS NOT NULL THEN '@' || TRIM(u.username) END,
                    u.phone
                ) AS "sender_name!"
            FROM messages m
            INNER JOIN users u ON u.id = m.sender_id
            WHERE m.chat_id = $1
              AND m.deleted_at IS NULL
              AND m.created_at > $2
              AND ($3::timestamptz IS NULL OR m.created_at > $3)
            ORDER BY m.created_at DESC
            LIMIT 30
            "#,
            chat_id,
            since,
            cleared_at
        )
        .fetch_all(&state.db)
        .await?
    } else {
        Vec::new()
    };

    let mut pairs: Vec<(String, String)> = if !unread_rows.is_empty() {
        unread_rows
            .into_iter()
            .rev()
            .filter_map(|r| {
                let body = r.text.or(r.transcript)?;
                let trimmed = body.trim().to_owned();
                if trimmed.is_empty() {
                    None
                } else {
                    Some((r.sender_name, trimmed))
                }
            })
            .collect()
    } else {
        let recent_rows = sqlx::query!(
            r#"
            SELECT
                m.text,
                m.transcript,
                m.created_at,
                COALESCE(
                    NULLIF(TRIM(u.display_name), ''),
                    NULLIF(TRIM(u.first_name), ''),
                    CASE WHEN NULLIF(TRIM(u.username), '') IS NOT NULL THEN '@' || TRIM(u.username) END,
                    u.phone
                ) AS "sender_name!"
            FROM messages m
            INNER JOIN users u ON u.id = m.sender_id
            WHERE m.chat_id = $1
              AND m.deleted_at IS NULL
              AND ($2::timestamptz IS NULL OR m.created_at > $2)
            ORDER BY m.created_at DESC
            LIMIT 20
            "#,
            chat_id,
            cleared_at
        )
        .fetch_all(&state.db)
        .await?;

        recent_rows
            .into_iter()
            .rev()
            .filter_map(|r| {
                let body = r.text.or(r.transcript)?;
                let trimmed = body.trim().to_owned();
                if trimmed.is_empty() {
                    None
                } else {
                    Some((r.sender_name, trimmed))
                }
            })
            .collect()
    };

    let message_count = u32::try_from(pairs.len()).unwrap_or(u32::MAX);
    if pairs.is_empty() {
        return Ok(Json(ChatCatchupDto {
            chat_id,
            bullets: Vec::new(),
            message_count: 0,
        }));
    }
    if pairs.len() > 30 {
        pairs.truncate(30);
    }

    let thread_titles: Vec<String> = sqlx::query_scalar!(
        r#"
        SELECT title
        FROM threads
        WHERE chat_id = $1
        ORDER BY updated_at DESC
        LIMIT 5
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await?;

    let memory_lines: Vec<String> = sqlx::query!(
        r#"
        SELECT kind, content
        FROM chat_memories
        WHERE chat_id = $1
        ORDER BY created_at DESC
        LIMIT 8
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|m| format!("- [{}] {}", m.kind, m.content))
    .collect();

    let transcript_block = pairs
        .iter()
        .map(|(sender, body)| format!("- {sender}: {body}"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut prompt = format!("Recent chat messages:\n{transcript_block}");
    if !thread_titles.is_empty() {
        prompt.push_str(&format!("\n\nActive threads: {}", thread_titles.join(", ")));
    }
    if !memory_lines.is_empty() {
        prompt.push_str(&format!("\n\nChat memories:\n{}", memory_lines.join("\n")));
    }

    let bullets = match state
        .ai
        .llm
        .complete_json(CATCHUP_SYSTEM_PROMPT, &prompt)
        .await
    {
        Ok(json) => {
            let parsed = parse_catchup_bullets(&json);
            if parsed.is_empty() {
                fallback_catchup_bullets(&pairs, &thread_titles)
            } else {
                parsed
            }
        }
        Err(_) => fallback_catchup_bullets(&pairs, &thread_titles),
    };

    Ok(Json(ChatCatchupDto {
        chat_id,
        bullets,
        message_count,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_urls_handles_punctuation_and_deduplicates() {
        let text = "Check https://contexta.app/docs, (http://example.org/spec) and https://contexta.app/docs.";
        let urls = extract_urls_from_text(text);
        assert_eq!(
            urls,
            vec![
                "https://contexta.app/docs".to_owned(),
                "http://example.org/spec".to_owned(),
            ]
        );
    }

    #[test]
    fn message_preview_falls_back_by_kind() {
        assert_eq!(
            message_preview("text", Some("hello".to_owned()), None, None).as_deref(),
            Some("hello")
        );
        assert_eq!(
            message_preview("voice", None, Some("spoken note".to_owned()), None).as_deref(),
            Some("🎤 spoken note")
        );
        assert_eq!(
            message_preview(
                "voice",
                None,
                Some("Очень длинное голосовое сообщение про встречу в пятницу вечером".to_owned()),
                None
            )
            .as_deref(),
            Some("🎤 Очень длинное голосовое сообщение про вс…")
        );
        assert_eq!(
            message_preview(
                "voice",
                None,
                None,
                Some("7f3a1234-raw-uuid.ogg".to_owned())
            )
            .as_deref(),
            Some("🎤 Голосовое сообщение")
        );
        assert_eq!(
            message_preview("file", None, None, Some("spec.pdf".to_owned())).as_deref(),
            Some("[File: spec.pdf]")
        );
    }

    #[test]
    fn catchup_parsers_clean_bullets_and_provide_fallback() {
        let parsed = parse_catchup_bullets(&serde_json::json!({
            "bullets": [
                "• Договорились встретиться в 18:00",
                "- Проверить презентацию",
                "   ",
                "* Третий пункт",
                "Четвёртый лишний"
            ]
        }));
        assert_eq!(
            parsed,
            vec![
                "Договорились встретиться в 18:00",
                "Проверить презентацию",
                "Третий пункт",
            ]
        );

        let fallback = fallback_catchup_bullets(
            &[
                ("Алиса".to_owned(), "Сдаём отчёт завтра".to_owned()),
                ("Боб".to_owned(), "Ок, пришлю правки вечером".to_owned()),
            ],
            &["Отчёт".to_owned()],
        );
        assert_eq!(fallback.len(), 3);
        assert!(fallback[0].contains("Отчёт"));
        assert!(fallback[1].contains("Алиса"));

        assert!(CATCHUP_SYSTEM_PROMPT.contains("STRICT SINGLE-LANGUAGE PURITY"));
        assert!(CATCHUP_SYSTEM_PROMPT.contains("NEVER mix English words"));
    }
}
