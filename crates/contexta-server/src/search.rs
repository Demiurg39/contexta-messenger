//! Baseline exact/semantic search and chat memory item completion endpoints.

use axum::extract::{Path, Query, State};
use axum::routing::{get, patch};
use axum::{Json, Router};
use contexta_common::{
    MemoryItemDto, MessageDto, SearchQueryMode, SearchResponseDto, SearchResultDto,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::chats;
use crate::error::ApiError;
use crate::messages;
use crate::state::AppState;

/// Maximum number of search hits returned per query.
const SEARCH_RESULT_LIMIT: i64 = 50;

/// Query parameters for `GET /api/v1/search`.
#[derive(Debug, Clone, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub chat_id: Option<Uuid>,
}

/// Request payload for `PATCH /api/v1/memories/{id}`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ToggleMemoryDoneRequest {
    pub is_done: bool,
}

/// Builds the `/api/v1/search` and `/api/v1/memories` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/search", get(search_messages))
        .route("/api/v1/memories/{id}", patch(toggle_memory_done))
}

/// Escapes SQL `LIKE`/`ILIKE` wildcard metacharacters (`\`, `%`, `_`) and wraps in `%...%`.
pub fn build_ilike_pattern(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len() + 2);
    escaped.push('%');
    for ch in raw.chars() {
        match ch {
            '\\' | '%' | '_' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            other => escaped.push(other),
        }
    }
    escaped.push('%');
    escaped
}

async fn search_messages(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<SearchQuery>,
) -> Result<Json<SearchResponseDto>, ApiError> {
    let parsed = SearchQueryMode::parse(&query.q);
    if parsed.query.is_empty() {
        return Ok(Json(SearchResponseDto {
            mode: parsed.mode,
            ai_answer: None,
            citations: Vec::new(),
            results: Vec::new(),
        }));
    }

    if let Some(chat_id) = query.chat_id {
        let _ = chats::ensure_chat_member(&state.db, chat_id, auth.user_id).await?;
    }

    let ilike_pattern = build_ilike_pattern(&parsed.query);

    // Stage 1 baseline: Exact uses ILIKE + pg_trgm similarity; Semantic falls back to text search
    // with `ai_answer: None` until Stage 3 plugs in pgvector RAG.
    let rows = sqlx::query!(
        r#"
        SELECT
            m.id,
            m.chat_id,
            m.sender_id,
            m.thread_id,
            m.reply_to_id,
            m.kind,
            m.text,
            m.transcript,
            m.sent_by_twin,
            m.delivery_status,
            m.attachment_url,
            m.attachment_mime,
            m.attachment_name,
            m.attachment_size,
            m.attachment_duration_ms,
            m.created_at,
            m.edited_at,
            COALESCE(c.title, 'Direct Chat') AS "chat_title!",
            GREATEST(
                similarity(COALESCE(m.text, ''), $2),
                similarity(COALESCE(m.transcript, ''), $2)
            )::real AS "score!"
        FROM messages m
        INNER JOIN chat_members cm
            ON cm.chat_id = m.chat_id AND cm.user_id = $1
        INNER JOIN chats c
            ON c.id = m.chat_id
        WHERE m.deleted_at IS NULL
          AND (cm.history_cleared_at IS NULL OR m.created_at > cm.history_cleared_at)
          AND ($3::uuid IS NULL OR m.chat_id = $3)
          AND (
              m.text ILIKE $4 ESCAPE '\'
              OR m.transcript ILIKE $4 ESCAPE '\'
              OR similarity(COALESCE(m.text, ''), $2) > 0.25
              OR similarity(COALESCE(m.transcript, ''), $2) > 0.25
          )
        ORDER BY "score!" DESC, m.created_at DESC
        LIMIT $5
        "#,
        auth.user_id,
        parsed.query,
        query.chat_id,
        ilike_pattern,
        SEARCH_RESULT_LIMIT
    )
    .fetch_all(&state.db)
    .await?;

    let mut results = Vec::with_capacity(rows.len());
    for row in rows {
        let snippet = row.text.clone().or_else(|| row.transcript.clone());
        let message = MessageDto {
            id: row.id,
            chat_id: row.chat_id,
            sender_id: row.sender_id,
            thread_id: row.thread_id,
            reply_to_id: row.reply_to_id,
            kind: messages::parse_message_kind(&row.kind)?,
            text: row.text,
            transcript: row.transcript,
            sent_by_twin: row.sent_by_twin,
            delivery_status: messages::parse_delivery_status(&row.delivery_status)?,
            attachment: messages::build_attachment_dto(
                row.attachment_url,
                row.attachment_mime,
                row.attachment_name,
                row.attachment_size,
                row.attachment_duration_ms,
            ),
            created_at: row.created_at,
            edited_at: row.edited_at,
        };

        results.push(SearchResultDto {
            message,
            chat_title: row.chat_title,
            score: row.score,
            mode: parsed.mode,
            snippet,
        });
    }

    Ok(Json(SearchResponseDto {
        mode: parsed.mode,
        ai_answer: None,
        citations: Vec::new(),
        results,
    }))
}

async fn toggle_memory_done(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(memory_id): Path<Uuid>,
    Json(payload): Json<ToggleMemoryDoneRequest>,
) -> Result<Json<MemoryItemDto>, ApiError> {
    let row = sqlx::query!(
        r#"
        UPDATE chat_memories m
        SET is_done = $2, updated_at = NOW()
        FROM chat_members cm
        WHERE m.id = $1
          AND cm.chat_id = m.chat_id
          AND cm.user_id = $3
        RETURNING
            m.id,
            m.chat_id,
            m.source_message_id,
            m.kind,
            m.content,
            m.is_done,
            m.due_at,
            m.created_at
        "#,
        memory_id,
        payload.is_done,
        auth.user_id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("memory item not found"))?;

    Ok(Json(MemoryItemDto {
        id: row.id,
        chat_id: row.chat_id,
        source_message_id: row.source_message_id,
        kind: chats::parse_memory_kind(&row.kind)?,
        content: row.content,
        is_done: row.is_done,
        due_at: row.due_at,
        created_at: row.created_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_ilike_pattern_escapes_sql_wildcards() {
        assert_eq!(build_ilike_pattern("invoice"), "%invoice%");
        assert_eq!(
            build_ilike_pattern("100%_off\\now"),
            "%100\\%\\_off\\\\now%"
        );
    }
}
