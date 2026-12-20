//! Unified Hybrid Search (PostgreSQL `ILIKE`/`pg_trgm` exact search + `pgvector` HNSW RAG)
//! and chat memory item completion endpoints.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use contexta_common::{
    MemoryItemDto, MemoryKind, MemoryVisibility, MessageDto, SearchQueryMode, SearchResponseDto,
    SearchResultDto, ServerEvent,
};
use pgvector::Vector;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ai::threading::cosine_similarity_from_distance;
use crate::ai::traits::AiError;
use crate::auth::AuthUser;
use crate::chats;
use crate::error::ApiError;
use crate::messages;
use crate::state::AppState;

/// Maximum number of exact search hits returned per query.
const SEARCH_RESULT_LIMIT: i64 = 50;

/// Number of nearest-neighbor messages retrieved for semantic RAG synthesis.
const SEMANTIC_TOP_K: i64 = 10;

const RAG_SYSTEM_PROMPT: &str = "Answer the user's question concisely and naturally using ONLY the provided chat messages and memories.\n\
CRITICAL RULES:\n\
- Respond STRICTLY in the same language as the user's question (Russian for Russian queries, English for English queries).\n\
- Refer to messages naturally by sender name, chat name, and context.\n\
- STRICTLY FORBID outputting raw message UUIDs, database IDs, or technical metadata (NEVER write \"ID 46a9bb6f-...\" or \"[msg:...]\").\n\
- Stick strictly to the retrieved facts and do not invent information.";

/// Formats a single retrieved message as a clean, UUID-free context line for RAG synthesis.
pub fn format_rag_context_line(
    sender_name: &str,
    chat_title: &str,
    created_at: chrono::DateTime<chrono::Utc>,
    snippet: &str,
) -> String {
    format!(
        "- {} (chat: {}, {}): {}",
        sender_name.trim(),
        chat_title.trim(),
        created_at.format("%Y-%m-%d %H:%M"),
        snippet.trim()
    )
}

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

/// Request payload for `POST /api/v1/chats/{id}/memories`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateMemoryRequest {
    pub content: String,
    pub kind: Option<MemoryKind>,
    pub source_message_id: Option<Uuid>,
    pub visibility: Option<MemoryVisibility>,
    pub due_at: Option<DateTime<Utc>>,
}

/// Builds the `/api/v1/search` and `/api/v1/memories` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/search", get(search_messages))
        .route("/api/v1/chats/{id}/memories", post(create_memory))
        .route(
            "/api/v1/memories/{id}",
            patch(toggle_memory_done).delete(delete_memory),
        )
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

    if parsed.mode == SearchQueryMode::Semantic {
        if let Some(rag_response) =
            try_semantic_rag_search(&state, auth.user_id, &parsed.query, query.chat_id).await?
        {
            return Ok(Json(rag_response));
        }
    }

    let results = text_search(
        &state,
        auth.user_id,
        &parsed.query,
        query.chat_id,
        parsed.mode,
    )
    .await?;

    Ok(Json(SearchResponseDto {
        mode: parsed.mode,
        ai_answer: None,
        citations: Vec::new(),
        results,
    }))
}

async fn try_semantic_rag_search(
    state: &AppState,
    user_id: Uuid,
    query_text: &str,
    chat_id: Option<Uuid>,
) -> Result<Option<SearchResponseDto>, ApiError> {
    let query_vec = match state.ai.embeddings.embed(query_text).await {
        Ok(vec) => Vector::from(vec),
        Err(AiError::Disabled) => return Ok(None),
        Err(err) => {
            tracing::warn!(error = %err, "semantic search embedding failed; falling back to text search");
            return Ok(None);
        }
    };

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
            COALESCE(
                CASE WHEN c.kind = 'direct' THEN peer.peer_name ELSE NULL END,
                NULLIF(TRIM(c.title), ''),
                'Direct Chat'
            ) AS "chat_title!",
            COALESCE(
                NULLIF(TRIM(su.display_name), ''),
                NULLIF(TRIM(su.first_name), ''),
                CASE WHEN NULLIF(TRIM(su.username), '') IS NOT NULL THEN '@' || TRIM(su.username) END,
                su.phone
            ) AS "sender_name!",
            (m.embedding <=> $2) AS "distance!: f64"
        FROM messages m
        INNER JOIN chat_members cm
            ON cm.chat_id = m.chat_id AND cm.user_id = $1
        INNER JOIN chats c
            ON c.id = m.chat_id
        INNER JOIN users su
            ON su.id = m.sender_id
        LEFT JOIN LATERAL (
            SELECT
                COALESCE(
                    NULLIF(TRIM(u.display_name), ''),
                    NULLIF(TRIM(u.first_name), ''),
                    CASE WHEN NULLIF(TRIM(u.username), '') IS NOT NULL THEN '@' || TRIM(u.username) END,
                    u.phone
                ) AS peer_name
            FROM chat_members pm
            INNER JOIN users u ON u.id = pm.user_id
            WHERE pm.chat_id = c.id
              AND pm.user_id <> $1
            LIMIT 1
        ) peer ON c.kind = 'direct'
        WHERE m.deleted_at IS NULL
          AND m.embedding IS NOT NULL
          AND (cm.history_cleared_at IS NULL OR m.created_at > cm.history_cleared_at)
          AND ($3::uuid IS NULL OR m.chat_id = $3)
        ORDER BY m.embedding <=> $2 ASC, m.created_at DESC
        LIMIT $4
        "#,
        user_id,
        query_vec as Vector,
        chat_id,
        SEMANTIC_TOP_K
    )
    .fetch_all(&state.db)
    .await?;

    let mut citations = Vec::with_capacity(rows.len());
    let mut sender_names = Vec::with_capacity(rows.len());
    for row in rows {
        let snippet = row.text.clone().or_else(|| row.transcript.clone());
        let score = cosine_similarity_from_distance(row.distance);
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

        sender_names.push(row.sender_name.clone());
        citations.push(SearchResultDto {
            message,
            chat_title: row.chat_title,
            sender_name: Some(row.sender_name),
            score,
            mode: SearchQueryMode::Semantic,
            snippet,
        });
    }

    let memory_rows = sqlx::query!(
        r#"
        SELECT m.kind, m.content, m.due_at
        FROM chat_memories m
        INNER JOIN chat_members cm
            ON cm.chat_id = m.chat_id AND cm.user_id = $1
        WHERE ($2::uuid IS NULL OR m.chat_id = $2)
        ORDER BY m.created_at DESC
        LIMIT 10
        "#,
        user_id,
        chat_id
    )
    .fetch_all(&state.db)
    .await?;

    if citations.is_empty() && memory_rows.is_empty() {
        return Ok(None);
    }

    let mut context_lines = Vec::new();
    for (hit, sender_name) in citations.iter().zip(sender_names.iter()) {
        if let Some(ref snip) = hit.snippet {
            if !snip.trim().is_empty() {
                context_lines.push(format_rag_context_line(
                    sender_name,
                    &hit.chat_title,
                    hit.message.created_at,
                    snip,
                ));
            }
        }
    }
    for mem in &memory_rows {
        let due = mem
            .due_at
            .map(|d| format!(" (due {})", d.format("%Y-%m-%d")))
            .unwrap_or_default();
        context_lines.push(format!("- Memory ({}): {}{}", mem.kind, mem.content, due));
    }

    let prompt = format!(
        "Question: {query_text}\n\nRetrieved context:\n{}",
        context_lines.join("\n")
    );

    let ai_answer = match state.ai.llm.complete_text(RAG_SYSTEM_PROMPT, &prompt).await {
        Ok(answer) if !answer.trim().is_empty() => Some(answer.trim().to_owned()),
        Ok(_) => None,
        Err(AiError::Disabled) => None,
        Err(err) => {
            tracing::warn!(error = %err, "RAG answer synthesis failed; returning citations only");
            None
        }
    };

    Ok(Some(SearchResponseDto {
        mode: SearchQueryMode::Semantic,
        ai_answer,
        citations: citations.clone(),
        results: citations,
    }))
}

async fn text_search(
    state: &AppState,
    user_id: Uuid,
    query_text: &str,
    chat_id: Option<Uuid>,
    mode: SearchQueryMode,
) -> Result<Vec<SearchResultDto>, ApiError> {
    let ilike_pattern = build_ilike_pattern(query_text);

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
            COALESCE(
                CASE WHEN c.kind = 'direct' THEN peer.peer_name ELSE NULL END,
                NULLIF(TRIM(c.title), ''),
                'Direct Chat'
            ) AS "chat_title!",
            COALESCE(
                NULLIF(TRIM(su.display_name), ''),
                NULLIF(TRIM(su.first_name), ''),
                CASE WHEN NULLIF(TRIM(su.username), '') IS NOT NULL THEN '@' || TRIM(su.username) END,
                su.phone
            ) AS "sender_name!",
            GREATEST(
                similarity(COALESCE(m.text, ''), $2),
                similarity(COALESCE(m.transcript, ''), $2)
            )::real AS "score!"
        FROM messages m
        INNER JOIN chat_members cm
            ON cm.chat_id = m.chat_id AND cm.user_id = $1
        INNER JOIN chats c
            ON c.id = m.chat_id
        INNER JOIN users su
            ON su.id = m.sender_id
        LEFT JOIN LATERAL (
            SELECT
                COALESCE(
                    NULLIF(TRIM(u.display_name), ''),
                    NULLIF(TRIM(u.first_name), ''),
                    CASE WHEN NULLIF(TRIM(u.username), '') IS NOT NULL THEN '@' || TRIM(u.username) END,
                    u.phone
                ) AS peer_name
            FROM chat_members pm
            INNER JOIN users u ON u.id = pm.user_id
            WHERE pm.chat_id = c.id
              AND pm.user_id <> $1
            LIMIT 1
        ) peer ON c.kind = 'direct'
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
        user_id,
        query_text,
        chat_id,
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
            sender_name: Some(row.sender_name),
            score: row.score,
            mode,
            snippet,
        });
    }

    Ok(results)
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
            m.visibility,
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
        visibility: MemoryVisibility::from_str_lossy(&row.visibility),
        is_done: row.is_done,
        due_at: row.due_at,
        created_at: row.created_at,
    }))
}

fn memory_kind_to_str(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::Decision => "decision",
        MemoryKind::Task => "task",
        MemoryKind::Agreement => "agreement",
        MemoryKind::Fact => "fact",
        MemoryKind::Deadline => "deadline",
    }
}

async fn create_memory(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
    Json(payload): Json<CreateMemoryRequest>,
) -> Result<(StatusCode, Json<MemoryItemDto>), ApiError> {
    let _ = chats::ensure_chat_member(&state.db, chat_id, auth.user_id).await?;

    let content = payload.content.trim().to_owned();
    if content.is_empty() {
        return Err(ApiError::validation("memory content cannot be empty"));
    }
    if content.chars().count() > 500 {
        return Err(ApiError::validation(
            "memory content must be at most 500 characters",
        ));
    }

    if let Some(source_message_id) = payload.source_message_id {
        let valid_msg = sqlx::query_scalar!(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM messages
                WHERE id = $1 AND chat_id = $2 AND deleted_at IS NULL
            ) AS "exists!"
            "#,
            source_message_id,
            chat_id
        )
        .fetch_one(&state.db)
        .await?;
        if !valid_msg {
            return Err(ApiError::not_found("source message not found in this chat"));
        }
    }

    let kind = payload.kind.unwrap_or(MemoryKind::Fact);
    let kind_str = memory_kind_to_str(kind);
    let visibility = payload.visibility.unwrap_or(MemoryVisibility::ChatOnly);
    let visibility_str = visibility.as_str();

    let row = sqlx::query!(
        r#"
        INSERT INTO chat_memories (
            chat_id,
            source_message_id,
            kind,
            content,
            visibility,
            due_at,
            created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING
            id,
            chat_id,
            source_message_id,
            kind,
            content,
            visibility,
            is_done,
            due_at,
            created_at
        "#,
        chat_id,
        payload.source_message_id,
        kind_str,
        content,
        visibility_str,
        payload.due_at,
        auth.user_id
    )
    .fetch_one(&state.db)
    .await?;

    let dto = MemoryItemDto {
        id: row.id,
        chat_id: row.chat_id,
        source_message_id: row.source_message_id,
        kind: chats::parse_memory_kind(&row.kind)?,
        content: row.content,
        visibility: MemoryVisibility::from_str_lossy(&row.visibility),
        is_done: row.is_done,
        due_at: row.due_at,
        created_at: row.created_at,
    };

    let members = chats::chat_member_ids(&state.db, chat_id).await?;
    state
        .ws
        .broadcast_to_users(
            &members,
            ServerEvent::MemoryExtracted {
                memory: dto.clone(),
            },
        )
        .await;

    Ok((StatusCode::CREATED, Json(dto)))
}

async fn delete_memory(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(memory_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let existing = sqlx::query!(
        r#"
        SELECT chat_id
        FROM chat_memories
        WHERE id = $1
        "#,
        memory_id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("memory item not found"))?;

    let _ = chats::ensure_chat_member(&state.db, existing.chat_id, auth.user_id).await?;

    sqlx::query!("DELETE FROM chat_memories WHERE id = $1", memory_id)
        .execute(&state.db)
        .await?;

    Ok(StatusCode::NO_CONTENT)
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

    #[test]
    fn rag_context_line_and_prompt_exclude_raw_uuids() {
        use chrono::TimeZone;

        let ts = chrono::Utc
            .with_ymd_and_hms(2026, 12, 18, 10, 30, 0)
            .unwrap();
        let line = format_rag_context_line("Алиса", "Алиса", ts, "Встреча в пятницу в 15:00");
        assert!(line.contains("Алиса"));
        assert!(line.contains("Встреча в пятницу в 15:00"));
        assert!(!line.contains("msg:"));
        assert!(RAG_SYSTEM_PROMPT.contains("STRICTLY FORBID"));
        assert!(RAG_SYSTEM_PROMPT.contains("UUID"));
    }
}
