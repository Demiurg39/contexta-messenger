//! Adaptive per-chat session state machine and Unified Session Digest (batch embeddings,
//! all-history thread matching, single-pass LLM threading + memory visibility + relationships).

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use contexta_common::{MemoryItemDto, MemoryKind, MemoryVisibility, ServerEvent, ThreadDto};
use pgvector::Vector;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::ai::memory::{is_duplicate_memory, memory_kind_to_str, parse_memory_kind_str};
use crate::ai::openai::normalize_embedding;
use crate::ai::threading::{
    cosine_similarity_vecs, is_casual_small_talk, next_color_idx, sanitize_topic_title,
    update_running_centroid,
};
use crate::ai::traits::AiError;
use crate::ai::EMBEDDING_DIM;
use crate::chats;
use crate::messages;
use crate::state::AppState;

/// Number of top historical threads retrieved via `pgvector` across all chat history.
pub const DIGEST_TOP_THREADS_LIMIT: i64 = 5;

/// Minimum cosine similarity required before an omitted message or proposed new thread may be
/// attached to an existing thread (prevents force-merging unrelated topics).
pub const STRICT_THREAD_MERGE_SIMILARITY: f32 = 0.72;

/// Very high cosine similarity threshold where two embeddings represent virtually the same topic
/// even without lexical overlap.
pub const HIGH_CONFIDENCE_MERGE_SIMILARITY: f32 = 0.82;

fn extract_topic_tokens(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .replace('ё', "е")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|tok| tok.chars().count() >= 4)
        .map(ToOwned::to_owned)
        .collect()
}

fn topic_tokens_overlap(a: &HashSet<String>, b: &HashSet<String>) -> bool {
    a.iter().any(|wa| {
        b.iter().any(|wb| {
            if wa == wb {
                return true;
            }
            let min_chars = wa.chars().count().min(wb.chars().count());
            if min_chars >= 5 {
                let stem_len = (min_chars - 1).min(5);
                wa.chars().take(stem_len).eq(wb.chars().take(stem_len))
            } else {
                false
            }
        })
    })
}

/// Decides whether a newly proposed thread should fold into an existing historical thread.
///
/// Never merges below [`STRICT_THREAD_MERGE_SIMILARITY`] (`0.72`). Between `0.72` and `0.82`,
/// requires matching topic vocabulary between the proposed title and existing thread title/summary.
pub fn should_merge_new_thread_into_existing(
    cosine_sim: f32,
    proposed_title: &str,
    existing_title: &str,
    existing_summary: Option<&str>,
) -> bool {
    if cosine_sim < STRICT_THREAD_MERGE_SIMILARITY {
        return false;
    }
    if cosine_sim >= HIGH_CONFIDENCE_MERGE_SIMILARITY {
        return true;
    }
    let proposed_tokens = extract_topic_tokens(proposed_title);
    if proposed_tokens.is_empty() {
        return false;
    }
    let mut existing_tokens = extract_topic_tokens(existing_title);
    if let Some(summary) = existing_summary {
        existing_tokens.extend(extract_topic_tokens(summary));
    }
    topic_tokens_overlap(&proposed_tokens, &existing_tokens)
}

/// Active timer mode for a chat's buffered AI session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionTimerMode {
    /// Standard inactivity timer reset by new messages and typing events.
    Idle,
    /// Accelerated timer armed once all participants in the chat have gone offline.
    Offline,
}

/// Configurable thresholds governing when a chat session flushes to the Unified Digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionPolicy {
    pub idle_secs: u64,
    pub offline_secs: u64,
    pub max_messages: usize,
}

/// Pure scheduling decision returned by the session state machine transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionScheduleDecision {
    /// Flush the chat's buffered messages immediately.
    FlushNow,
    /// Cancel any previous timer and arm a new timer with the given delay and mode.
    ArmTimer {
        delay_secs: u64,
        mode: SessionTimerMode,
    },
    /// Keep existing state unchanged.
    NoChange,
}

/// Evaluates how to schedule a chat session after buffering a new message.
pub fn evaluate_message_arrival(
    buffered_len: usize,
    policy: SessionPolicy,
) -> SessionScheduleDecision {
    if buffered_len == 0 {
        return SessionScheduleDecision::NoChange;
    }
    if buffered_len >= policy.max_messages.max(1) {
        SessionScheduleDecision::FlushNow
    } else {
        SessionScheduleDecision::ArmTimer {
            delay_secs: policy.idle_secs.max(1),
            mode: SessionTimerMode::Idle,
        }
    }
}

/// Evaluates whether a typing event resets the chat's session inactivity timer.
pub fn evaluate_typing_activity(
    has_buffered: bool,
    policy: SessionPolicy,
) -> SessionScheduleDecision {
    if has_buffered {
        SessionScheduleDecision::ArmTimer {
            delay_secs: policy.idle_secs.max(1),
            mode: SessionTimerMode::Idle,
        }
    } else {
        SessionScheduleDecision::NoChange
    }
}

/// Evaluates whether all participants going offline accelerates the chat's flush timer.
pub fn evaluate_all_participants_offline(
    has_buffered: bool,
    current_mode: Option<SessionTimerMode>,
    policy: SessionPolicy,
) -> SessionScheduleDecision {
    if !has_buffered {
        return SessionScheduleDecision::NoChange;
    }
    if current_mode == Some(SessionTimerMode::Offline) {
        return SessionScheduleDecision::NoChange;
    }
    SessionScheduleDecision::ArmTimer {
        delay_secs: policy.offline_secs.max(1),
        mode: SessionTimerMode::Offline,
    }
}

/// Returns `true` when a proposed thread title is a generic placeholder like `"Тред #1"` or
/// `"Thread #2"` that must never overwrite or replace a meaningful topic title.
pub fn is_placeholder_thread_title(title: &str) -> bool {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_lowercase();
    if lower.starts_with("тред #")
        || lower.starts_with("тред №")
        || lower.starts_with("thread #")
        || lower == "тред"
        || lower == "thread"
        || lower == "general"
        || lower == "general topic"
        || lower == "общая тема"
        || lower == "разное"
        || lower == "приветствие"
        || lower == "greetings"
    {
        return true;
    }
    false
}

/// Explicit secret / high-sensitivity cues that force a memory's visibility to `secret` even if
/// an upstream LLM accidentally marks it as `shareable` or `chat_only`.
const SECRET_CUES: &[&str] = &[
    "никому не говори",
    "никому не рассказывай",
    "по секрету",
    "это секрет",
    "строго между нами",
    "между нами",
    "не говори никому",
    "не рассказывай никому",
    "держи в секрете",
    "конфиденциально",
    "пароль",
    "пин-код",
    "пинкод",
    "cvv",
    "код от карты",
    "don't tell anyone",
    "do not tell anyone",
    "keep it secret",
    "strictly between us",
    "between you and me",
    "password",
    "pin code",
    "confidential",
];

/// Defensive privacy guard: upgrades visibility to [`MemoryVisibility::Secret`] whenever either
/// the extracted memory or its source message contains explicit confidentiality/secret cues.
pub fn enforce_secret_visibility_guard(
    content: &str,
    source_text: Option<&str>,
    llm_visibility: MemoryVisibility,
) -> MemoryVisibility {
    if llm_visibility == MemoryVisibility::Secret {
        return MemoryVisibility::Secret;
    }

    let content_lower = content.to_lowercase();
    if SECRET_CUES.iter().any(|cue| content_lower.contains(cue)) {
        return MemoryVisibility::Secret;
    }

    if let Some(src) = source_text {
        let src_lower = src.to_lowercase();
        if SECRET_CUES.iter().any(|cue| src_lower.contains(cue)) {
            return MemoryVisibility::Secret;
        }
    }

    llm_visibility
}

/// Structured thread assignment parsed from the Unified Session Digest JSON output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadAssignmentTarget {
    Existing(Uuid),
    New {
        temp_id: String,
        title: String,
        summary: Option<String>,
    },
    Uncategorized,
}

/// Single message -> thread assignment entry from the Unified Session Digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestThreadAssignment {
    pub message_id: Uuid,
    pub target: ThreadAssignmentTarget,
}

/// Single extracted memory entry with visibility scope from the Unified Session Digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestMemoryItem {
    pub kind: MemoryKind,
    pub content: String,
    pub due_at: Option<DateTime<Utc>>,
    pub visibility: MemoryVisibility,
    pub source_message_id: Option<Uuid>,
}

/// Optional relationship context update inferred from the conversation batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestRelationshipUpdate {
    pub user_id: Uuid,
    pub peer_id: Uuid,
    pub role_label: String,
    pub formality: String,
    pub tone_notes: String,
}

/// Complete parsed output of the single Unified Session Digest LLM call.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedSessionDigest {
    pub thread_assignments: Vec<DigestThreadAssignment>,
    pub memories: Vec<DigestMemoryItem>,
    pub relationship_updates: Vec<DigestRelationshipUpdate>,
}

const UNIFIED_DIGEST_SYSTEM_PROMPT: &str = r#"You are Contexta's Unified Session Digest analyzer.
Analyze the buffered batch of chat messages and the top existing threads from this chat, and return ONE strict JSON object with three keys: `thread_assignments`, `memories`, and `relationship_updates`.

JSON SCHEMA:
{
  "thread_assignments": [
    {
      "message_id": "<uuid from messages>",
      "thread_id": "<existing thread uuid or null>",
      "new_thread": null OR { "temp_id": "t1", "title": "2-4 words", "summary": "1 concise sentence" }
    }
  ],
  "memories": [
    {
      "kind": "task" | "decision" | "agreement" | "fact" | "deadline",
      "content": "concise standalone statement in chat language",
      "deadline": "<optional ISO-8601 UTC string or null>",
      "visibility": "shareable" | "chat_only" | "secret",
      "source_message_id": "<uuid or null>"
    }
  ],
  "relationship_updates": [
    {
      "user_id": "<participant uuid>",
      "peer_id": "<other participant uuid>",
      "role_label": "friend | colleague | manager | client | family | classmate | partner",
      "formality": "casual | polite | formal",
      "tone_notes": "short description of communication style"
    }
  ]
}

STRICT RULES:
1. THREAD ASSIGNMENTS:
   - Include an entry in `thread_assignments` for EVERY `message_id` in `messages`.
   - Casual small talk, greetings, and short filler ("привет", "как дела", "ок", "понял", "спасибо", "hi", "ok") MUST have BOTH `thread_id: null` AND `new_thread: null` (uncategorized). NEVER create greeting or small-talk threads.
   - Reuse an existing thread from `existing_threads` ONLY when the message genuinely continues, updates, or returns to the EXACT SAME subject/project/event (e.g. updating slides/charts for an existing "Защита диплома" thread). NEVER force an unrelated topic (e.g. coursework complaints vs meeting at church, or work bugs vs dinner plans) into an existing thread!
   - When the message introduces a distinct new topic not covered by `existing_threads`, create `new_thread` grouping all related messages/replies on that topic under the SAME `new_thread.temp_id` (e.g. "t1").
   - Thread `title` MUST be 2 to 4 words strictly in ONE language matching the messages (Russian messages -> strictly Russian Cyrillic; NEVER bilingual duplicates, NEVER placeholders like "Тред #1" or "General").
2. MEMORIES & PRIVACY VISIBILITY (STRICT ANTI-TRIVIA FILTER):
   - Save ONLY durable, actionable, or genuinely important long-term facts: deadlines, tasks, concrete meeting/travel plans, technical or project decisions, health/medical schedules (e.g. vaccination dates/restrictions), and explicit secrets/credentials/PINs/passwords/gossip marked `secret`.
   - STRICTLY FORBID saving trivial one-off filler, physical mishaps, casual reactions, jokes, or memes (e.g., "tripped and fell", "saw a funny tiktok", "lol", "споткнулся и упал", "привет", "как дела", "спасибо"). If a batch has no durable facts or explicit secrets, return `"memories": []`.
   - Inspect EVERY message in `messages` independently so a durable schedule/availability fact is never skipped just because another message contains a secret.
   - Write `content` STRICTLY in the same language as the chat messages (English for English chats, Russian for Russian chats).
   - Always set `source_message_id` to the exact UUID of the message containing that fact.
   - Classify `visibility` strictly per memory item:
     * "secret": secrets, "никому не говори" / "между нами" / "don't tell anyone", private emotions/confessions, passwords/PINs/bank cards, salary/money/debts, private gossip.
     * "chat_only": project/chat-specific details, private plans with this peer, context belonging only to this chat.
     * "shareable": general availability/schedule ("in the office Tuesday at 11:00", "AI defense Monday at 13:00") or public facts safe to share with other contacts.
3. RELATIONSHIP UPDATES:
   - Only emit when the conversation clearly reveals the relationship or formality between two participants. Otherwise return [].
4. Output ONLY valid raw JSON with no markdown or commentary."#;

/// Parses the Unified Session Digest JSON payload defensively.
pub fn parse_digest_response(value: &Value) -> ParsedSessionDigest {
    let mut parsed = ParsedSessionDigest::default();

    if let Some(arr) = value.get("thread_assignments").and_then(Value::as_array) {
        for item in arr {
            let Some(msg_id) = item
                .get("message_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s.trim()).ok())
            else {
                continue;
            };

            let raw_thread_id = item
                .get("thread_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let target = if let Some(tid_str) = raw_thread_id {
                if let Ok(tid) = Uuid::parse_str(tid_str) {
                    ThreadAssignmentTarget::Existing(tid)
                } else {
                    // Model referenced a newly declared `temp_id` (e.g. `"t1"`) via `thread_id`.
                    ThreadAssignmentTarget::New {
                        temp_id: tid_str.to_owned(),
                        title: String::new(),
                        summary: None,
                    }
                }
            } else if let Some(temp_str) = item
                .get("new_thread")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                ThreadAssignmentTarget::New {
                    temp_id: temp_str.to_owned(),
                    title: String::new(),
                    summary: None,
                }
            } else if let Some(new_obj) = item.get("new_thread").and_then(Value::as_object) {
                let temp_id = new_obj
                    .get("temp_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("t1")
                    .to_owned();
                let title = new_obj
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .to_owned();
                let summary = new_obj
                    .get("summary")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                if !title.is_empty() && is_placeholder_thread_title(&title) {
                    ThreadAssignmentTarget::Uncategorized
                } else {
                    ThreadAssignmentTarget::New {
                        temp_id,
                        title,
                        summary,
                    }
                }
            } else {
                ThreadAssignmentTarget::Uncategorized
            };

            parsed.thread_assignments.push(DigestThreadAssignment {
                message_id: msg_id,
                target,
            });
        }
    }

    if let Some(arr) = value.get("memories").and_then(Value::as_array) {
        for item in arr {
            let Some(kind_raw) = item.get("kind").and_then(Value::as_str) else {
                continue;
            };
            let Some(kind) = parse_memory_kind_str(kind_raw) else {
                continue;
            };
            let Some(content) = item
                .get("content")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };

            let due_at = item
                .get("deadline")
                .or_else(|| item.get("due_at"))
                .and_then(Value::as_str)
                .and_then(|s| DateTime::parse_from_rfc3339(s.trim()).ok())
                .map(|dt| dt.with_timezone(&Utc));

            let visibility = item
                .get("visibility")
                .and_then(Value::as_str)
                .map(MemoryVisibility::from_str_lossy)
                .unwrap_or(MemoryVisibility::ChatOnly);

            let source_message_id = item
                .get("source_message_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s.trim()).ok());

            parsed.memories.push(DigestMemoryItem {
                kind,
                content: content.chars().take(500).collect(),
                due_at,
                visibility,
                source_message_id,
            });
        }
    }

    if let Some(arr) = value.get("relationship_updates").and_then(Value::as_array) {
        for item in arr {
            let Some(user_id) = item
                .get("user_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s.trim()).ok())
            else {
                continue;
            };
            let Some(peer_id) = item
                .get("peer_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s.trim()).ok())
            else {
                continue;
            };
            if user_id == peer_id {
                continue;
            }
            let role_label = item
                .get("role_label")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .chars()
                .take(80)
                .collect::<String>();
            let formality_raw = item
                .get("formality")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_else(|| "casual".to_owned());
            let formality = match formality_raw.as_str() {
                "formal" | "polite" | "casual" => formality_raw,
                _ => "casual".to_owned(),
            };
            let tone_notes = item
                .get("tone_notes")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .chars()
                .take(240)
                .collect::<String>();

            if role_label.is_empty() && tone_notes.is_empty() {
                continue;
            }

            parsed.relationship_updates.push(DigestRelationshipUpdate {
                user_id,
                peer_id,
                role_label,
                formality,
                tone_notes,
            });
        }
    }

    parsed
}

struct BufferedMessage {
    id: Uuid,
    sender_id: Uuid,
    sender_name: String,
    text: String,
    existing_thread_id: Option<Uuid>,
    embedding: Option<Vec<f32>>,
    created_at: DateTime<Utc>,
}

struct ExistingThreadRow {
    id: Uuid,
    title: String,
    summary: Option<String>,
    centroid: Option<Vec<f32>>,
    color_idx: u8,
    message_count: i32,
}

fn average_unit_vectors(vectors: &[&Vec<f32>]) -> Option<Vec<f32>> {
    if vectors.is_empty() {
        return None;
    }
    let mut sum = vec![0.0f32; EMBEDDING_DIM];
    for v in vectors {
        if v.len() == EMBEDDING_DIM {
            for (acc, &val) in sum.iter_mut().zip(v.iter()) {
                *acc += val;
            }
        }
    }
    normalize_embedding(sum).ok()
}

/// Executes the Unified Session Digest for a flushed batch of messages in `chat_id`.
pub async fn digest_chat_session(state: &AppState, chat_id: Uuid, message_ids: Vec<Uuid>) {
    if message_ids.is_empty() {
        return;
    }

    let rows = match sqlx::query!(
        r#"
        SELECT
            m.id,
            m.sender_id,
            m.text,
            m.transcript,
            m.thread_id,
            m.embedding AS "embedding: Vector",
            m.created_at,
            COALESCE(u.display_name, u.first_name, u.username, u.phone) AS "sender_name!"
        FROM messages m
        INNER JOIN users u ON u.id = m.sender_id
        WHERE m.chat_id = $1
          AND m.id = ANY($2)
          AND m.deleted_at IS NULL
        ORDER BY m.created_at ASC
        "#,
        chat_id,
        &message_ids
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            tracing::warn!(%chat_id, error = %err, "Unified Digest failed loading buffered messages");
            return;
        }
    };

    let mut batch: Vec<BufferedMessage> = rows
        .into_iter()
        .filter_map(|r| {
            let effective = match (r.text, r.transcript) {
                (Some(t), Some(tr)) if !t.trim().is_empty() && !tr.trim().is_empty() => {
                    format!("{}\n{}", t.trim(), tr.trim())
                }
                (Some(t), _) if !t.trim().is_empty() => t.trim().to_owned(),
                (_, Some(tr)) if !tr.trim().is_empty() => tr.trim().to_owned(),
                _ => return None,
            };
            Some(BufferedMessage {
                id: r.id,
                sender_id: r.sender_id,
                sender_name: r.sender_name,
                text: effective,
                existing_thread_id: r.thread_id,
                embedding: r.embedding.map(|v| v.to_vec()),
                created_at: r.created_at,
            })
        })
        .collect();

    if batch.is_empty() {
        return;
    }

    // 1. Batch embed any messages missing an embedding vector and persist them immediately.
    let missing_indices: Vec<usize> = batch
        .iter()
        .enumerate()
        .filter_map(|(idx, m)| m.embedding.is_none().then_some(idx))
        .collect();

    if !missing_indices.is_empty() {
        let texts_to_embed: Vec<String> = missing_indices
            .iter()
            .map(|&idx| batch[idx].text.clone())
            .collect();

        match state.ai.embeddings.embed_batch(&texts_to_embed).await {
            Ok(vectors) if vectors.len() == missing_indices.len() => {
                for (&idx, vec) in missing_indices.iter().zip(vectors) {
                    let msg_id = batch[idx].id;
                    let pg_vec = Vector::from(vec.clone());
                    if let Err(err) = sqlx::query!(
                        r#"
                        UPDATE messages
                        SET embedding = $2
                        WHERE id = $1
                        "#,
                        msg_id,
                        pg_vec as Vector
                    )
                    .execute(&state.db)
                    .await
                    {
                        tracing::warn!(%msg_id, error = %err, "failed persisting batch embedding");
                    }
                    batch[idx].embedding = Some(vec);
                }
            }
            Ok(_) => {
                tracing::warn!(%chat_id, "batch embedding length mismatch");
            }
            Err(AiError::Disabled) => return,
            Err(err) => {
                tracing::warn!(%chat_id, error = %err, "batch embedding failed during session digest");
            }
        }
    }

    // 2. If EVERY message in the flushed batch is casual small talk / greetings, skip LLM digest
    //    completely so small talk stays `thread_id = NULL` with zero wasted tokens.
    let has_substantive = batch.iter().any(|m| !is_casual_small_talk(&m.text));
    if !has_substantive {
        tracing::debug!(%chat_id, count = batch.len(), "session batch is pure casual small talk; skipping digest LLM call");
        return;
    }

    // 3. Query top-5 most similar existing threads across ALL history of this chat (NO 24h cutoff!).
    //    If embeddings failed (e.g., OpenRouter DEGRADED) OR no vectorized threads exist yet,
    //    gracefully fall back to the 5 most recently updated threads so the Unified Session Digest
    //    still runs thread assignment, memory extraction, and relationship updates.
    let topical_vecs: Vec<&Vec<f32>> = batch
        .iter()
        .filter(|m| !is_casual_small_talk(&m.text))
        .filter_map(|m| m.embedding.as_ref())
        .collect();
    let batch_centroid = average_unit_vectors(&topical_vecs);

    let mut existing_threads: Vec<ExistingThreadRow> = if let Some(ref centroid) = batch_centroid {
        let query_vec = Vector::from(centroid.clone());
        match sqlx::query!(
            r#"
            SELECT
                id,
                title,
                summary,
                centroid AS "centroid: Vector",
                color_idx,
                message_count
            FROM threads
            WHERE chat_id = $1
              AND centroid IS NOT NULL
            ORDER BY centroid <=> $2 ASC
            LIMIT $3
            "#,
            chat_id,
            query_vec as Vector,
            DIGEST_TOP_THREADS_LIMIT
        )
        .fetch_all(&state.db)
        .await
        {
            Ok(rows) => rows
                .into_iter()
                .map(|r| ExistingThreadRow {
                    id: r.id,
                    title: r.title,
                    summary: r.summary,
                    centroid: r.centroid.map(|v| v.to_vec()),
                    color_idx: u8::try_from(r.color_idx).unwrap_or(0),
                    message_count: r.message_count,
                })
                .collect(),
            Err(err) => {
                tracing::warn!(%chat_id, error = %err, "failed querying historical threads by vector");
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };

    if existing_threads.is_empty() {
        existing_threads = match sqlx::query!(
            r#"
            SELECT
                id,
                title,
                summary,
                centroid AS "centroid: Vector",
                color_idx,
                message_count
            FROM threads
            WHERE chat_id = $1
            ORDER BY updated_at DESC
            LIMIT $2
            "#,
            chat_id,
            DIGEST_TOP_THREADS_LIMIT
        )
        .fetch_all(&state.db)
        .await
        {
            Ok(rows) => rows
                .into_iter()
                .map(|r| ExistingThreadRow {
                    id: r.id,
                    title: r.title,
                    summary: r.summary,
                    centroid: r.centroid.map(|v| v.to_vec()),
                    color_idx: u8::try_from(r.color_idx).unwrap_or(0),
                    message_count: r.message_count,
                })
                .collect(),
            Err(err) => {
                tracing::warn!(%chat_id, error = %err, "failed querying recent threads");
                Vec::new()
            }
        };
    }

    // 4. Build ONE unified LLM prompt with existing threads, participants, and buffered messages.
    let member_rows = match sqlx::query!(
        r#"
        SELECT
            u.id,
            COALESCE(u.display_name, u.first_name, u.username, u.phone) AS "name!",
            u.gender
        FROM chat_members cm
        INNER JOIN users u ON u.id = cm.user_id
        WHERE cm.chat_id = $1
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            tracing::warn!(%chat_id, error = %err, "failed loading chat participants for digest");
            return;
        }
    };

    let member_ids: Vec<Uuid> = member_rows.iter().map(|r| r.id).collect();
    let member_set: HashSet<Uuid> = member_ids.iter().copied().collect();

    let payload = json!({
        "existing_threads": existing_threads.iter().map(|t| json!({
            "id": t.id,
            "title": t.title,
            "summary": t.summary,
        })).collect::<Vec<_>>(),
        "participants": member_rows.iter().map(|p| json!({
            "user_id": p.id,
            "name": p.name,
            "gender": p.gender,
        })).collect::<Vec<_>>(),
        "messages": batch.iter().map(|m| json!({
            "message_id": m.id,
            "sender_id": m.sender_id,
            "sender_name": m.sender_name,
            "text": m.text,
            "created_at": m.created_at.to_rfc3339(),
        })).collect::<Vec<_>>(),
    });

    let user_prompt = format!(
        "Analyze this chat session batch and return the Unified Session Digest JSON:\n{}",
        serde_json::to_string_pretty(&payload).unwrap_or_default()
    );

    let llm_value = match state
        .ai
        .llm
        .complete_json(UNIFIED_DIGEST_SYSTEM_PROMPT, &user_prompt)
        .await
    {
        Ok(val) => val,
        Err(AiError::Disabled) => return,
        Err(err) => {
            tracing::warn!(%chat_id, error = %err, "Unified Session Digest LLM call failed");
            return;
        }
    };

    let digest = parse_digest_response(&llm_value);

    // 5. Persist thread assignments (preserving valid titles, skipping casual small talk).
    apply_thread_assignments(
        state,
        chat_id,
        &member_ids,
        &batch,
        &existing_threads,
        &digest,
    )
    .await;

    // 6. Persist extracted memories with strict visibility guard and deduplication.
    apply_digest_memories(state, chat_id, &member_ids, &batch, &digest).await;

    // 7. Persist relationship context updates.
    apply_relationship_updates(state, chat_id, &member_set, &digest).await;
}

async fn apply_thread_assignments(
    state: &AppState,
    chat_id: Uuid,
    member_ids: &[Uuid],
    batch: &[BufferedMessage],
    existing_threads: &[ExistingThreadRow],
    digest: &ParsedSessionDigest,
) {
    let msg_map: HashMap<Uuid, &BufferedMessage> = batch.iter().map(|m| (m.id, m)).collect();
    let existing_map: HashMap<Uuid, &ExistingThreadRow> =
        existing_threads.iter().map(|t| (t.id, t)).collect();

    // Group assignments by target existing thread ID or new thread temp_id.
    let mut existing_groups: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    let mut new_groups: HashMap<String, (String, Option<String>, Vec<Uuid>)> = HashMap::new();

    for assignment in &digest.thread_assignments {
        let Some(msg) = msg_map.get(&assignment.message_id) else {
            continue;
        };
        // Never overwrite an already-assigned message thread_id or categorize casual small talk.
        if msg.existing_thread_id.is_some() || is_casual_small_talk(&msg.text) {
            continue;
        }

        match &assignment.target {
            ThreadAssignmentTarget::Existing(tid) => {
                if existing_map.contains_key(tid) {
                    existing_groups.entry(*tid).or_default().push(msg.id);
                }
            }
            ThreadAssignmentTarget::New {
                temp_id,
                title,
                summary,
            } => {
                let entry = new_groups
                    .entry(temp_id.clone())
                    .or_insert_with(|| (String::new(), None, Vec::new()));
                if entry.0.is_empty() && !title.is_empty() && !is_placeholder_thread_title(title) {
                    entry.0 = title.clone();
                }
                if entry.1.is_none() && summary.is_some() {
                    entry.1 = summary.clone();
                }
                entry.2.push(msg.id);
            }
            ThreadAssignmentTarget::Uncategorized => {}
        }
    }

    // Strict vector-similarity backstop for omitted substantive messages: only attach when cosine
    // similarity is genuinely high (`>= STRICT_THREAD_MERGE_SIMILARITY`, i.e., 0.72) so unrelated
    // topics are NEVER force-merged into an existing thread.
    let strict_threshold = STRICT_THREAD_MERGE_SIMILARITY;
    let mut explicitly_handled: HashSet<Uuid> = digest
        .thread_assignments
        .iter()
        .map(|a| a.message_id)
        .collect();
    // Also treat messages that got assigned to a valid target as already assigned.
    let mut assigned_msg_ids: HashSet<Uuid> = HashSet::new();
    for ids in existing_groups.values() {
        assigned_msg_ids.extend(ids.iter().copied());
    }
    for (_, _, ids) in new_groups.values() {
        assigned_msg_ids.extend(ids.iter().copied());
    }

    for msg in batch {
        if msg.existing_thread_id.is_some()
            || is_casual_small_talk(&msg.text)
            || assigned_msg_ids.contains(&msg.id)
        {
            continue;
        }
        // Only recover messages omitted by the LLM (never override an explicit `null` decision).
        let was_omitted = !explicitly_handled.contains(&msg.id);
        if !was_omitted {
            continue;
        }
        let Some(ref msg_emb) = msg.embedding else {
            continue;
        };

        // Check newly proposed batch threads first (same conversation turn).
        let mut best_new: Option<(String, f32)> = None;
        for (temp_id, (_, _, ids)) in &new_groups {
            let vecs: Vec<&Vec<f32>> = ids
                .iter()
                .filter_map(|id| msg_map.get(id).and_then(|m| m.embedding.as_ref()))
                .collect();
            if let Some(c) = average_unit_vectors(&vecs) {
                let sim = cosine_similarity_vecs(msg_emb, &c);
                if sim >= strict_threshold && best_new.as_ref().is_none_or(|(_, s)| sim > *s) {
                    best_new = Some((temp_id.clone(), sim));
                }
            }
        }
        if let Some((temp_id, _)) = best_new {
            if let Some(entry) = new_groups.get_mut(&temp_id) {
                entry.2.push(msg.id);
                assigned_msg_ids.insert(msg.id);
                explicitly_handled.insert(msg.id);
                continue;
            }
        }

        let best_existing = existing_threads
            .iter()
            .filter_map(|t| {
                let c = t.centroid.as_ref()?;
                let sim = cosine_similarity_vecs(msg_emb, c);
                (sim >= strict_threshold
                    && should_merge_new_thread_into_existing(
                        sim,
                        &msg.text,
                        &t.title,
                        t.summary.as_deref(),
                    ))
                .then_some((t.id, sim))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id);
        if let Some(tid) = best_existing {
            existing_groups.entry(tid).or_default().push(msg.id);
            assigned_msg_ids.insert(msg.id);
        }
    }

    // Strict deduplication backstop: only fold a LLM-proposed `new_thread` into an existing
    // historical thread when cosine similarity is genuinely high (`>= 0.72`) with matching topic
    // context (or `>= 0.82` pure cosine). Never force-merge unrelated subjects.
    let mut final_new_groups: HashMap<String, (String, Option<String>, Vec<Uuid>)> = HashMap::new();
    for (temp_id, (raw_title, summary, assigned_ids)) in new_groups {
        let vecs: Vec<&Vec<f32>> = assigned_ids
            .iter()
            .filter_map(|id| msg_map.get(id).and_then(|m| m.embedding.as_ref()))
            .collect();
        let best_existing = average_unit_vectors(&vecs).and_then(|new_centroid| {
            existing_threads
                .iter()
                .filter_map(|t| {
                    let existing_c = t.centroid.as_ref()?;
                    let sim = cosine_similarity_vecs(&new_centroid, existing_c);
                    should_merge_new_thread_into_existing(
                        sim,
                        &raw_title,
                        &t.title,
                        t.summary.as_deref(),
                    )
                    .then_some((t.id, sim))
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(id, _)| id)
        });

        if let Some(matched_tid) = best_existing {
            existing_groups
                .entry(matched_tid)
                .or_default()
                .extend(assigned_ids);
        } else {
            final_new_groups.insert(temp_id, (raw_title, summary, assigned_ids));
        }
    }

    // Apply existing-thread updates (NEVER overwrite valid `title`!).
    for (thread_id, assigned_ids) in existing_groups {
        let Some(existing) = existing_map.get(&thread_id) else {
            continue;
        };
        let assigned_msgs: Vec<&BufferedMessage> = assigned_ids
            .iter()
            .filter_map(|id| msg_map.get(id).copied())
            .collect();
        if assigned_msgs.is_empty() {
            continue;
        }

        let mut centroid = existing.centroid.clone();
        for (count, m) in (existing.message_count..).zip(&assigned_msgs) {
            if let Some(ref emb) = m.embedding {
                centroid = Some(match centroid {
                    Some(prev) => update_running_centroid(&prev, count, emb).unwrap_or(prev),
                    None => emb.clone(),
                });
            }
        }
        let latest_ts = assigned_msgs
            .iter()
            .map(|m| m.created_at)
            .max()
            .unwrap_or_else(Utc::now);

        let pg_centroid = centroid.map(Vector::from);
        let updated_row = match sqlx::query!(
            r#"
            UPDATE threads
            SET
                centroid = COALESCE($2, centroid),
                message_count = message_count + $3,
                last_message_at = GREATEST(COALESCE(last_message_at, $4), $4),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, chat_id, title, summary, color_idx, message_count, last_message_at
            "#,
            thread_id,
            pg_centroid as Option<Vector>,
            i32::try_from(assigned_ids.len()).unwrap_or(1),
            latest_ts
        )
        .fetch_one(&state.db)
        .await
        {
            Ok(row) => row,
            Err(err) => {
                tracing::warn!(%thread_id, error = %err, "failed updating existing thread in digest");
                continue;
            }
        };

        if let Err(err) = sqlx::query!(
            r#"
            UPDATE messages
            SET thread_id = $2
            WHERE id = ANY($1)
            "#,
            &assigned_ids,
            thread_id
        )
        .execute(&state.db)
        .await
        {
            tracing::warn!(%thread_id, error = %err, "failed assigning messages to existing thread");
            continue;
        }

        let thread_dto = ThreadDto {
            id: updated_row.id,
            chat_id: updated_row.chat_id,
            title: updated_row.title,
            summary: updated_row.summary,
            color_idx: u8::try_from(updated_row.color_idx).unwrap_or(existing.color_idx),
            message_count: u32::try_from(updated_row.message_count).unwrap_or(0),
            last_message_at: updated_row.last_message_at,
        };
        state
            .ws
            .broadcast_to_users(
                member_ids,
                ServerEvent::ThreadUpdated { thread: thread_dto },
            )
            .await;

        for msg_id in assigned_ids {
            if let Ok(Some(dto)) = messages::fetch_message_dto(&state.db, msg_id).await {
                state
                    .ws
                    .broadcast_to_users(member_ids, ServerEvent::MessageUpdated { message: dto })
                    .await;
            }
        }
    }

    // Create new threads for each remaining `temp_id` group.
    if final_new_groups.is_empty() {
        return;
    }

    let mut thread_count = sqlx::query!(
        r#"
        SELECT COUNT(*)::bigint AS "count!"
        FROM threads
        WHERE chat_id = $1
        "#,
        chat_id
    )
    .fetch_one(&state.db)
    .await
    .map(|r| r.count)
    .unwrap_or(0);

    for (_temp_id, (raw_title, summary, assigned_ids)) in final_new_groups {
        let assigned_msgs: Vec<&BufferedMessage> = assigned_ids
            .iter()
            .filter_map(|id| msg_map.get(id).copied())
            .collect();
        if assigned_msgs.is_empty() {
            continue;
        }

        if raw_title.is_empty() || is_placeholder_thread_title(&raw_title) {
            continue;
        }
        let combined_text = assigned_msgs
            .iter()
            .map(|m| m.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let clean_title = sanitize_topic_title(&raw_title, &combined_text);
        if is_placeholder_thread_title(&clean_title) {
            continue;
        }

        let vecs: Vec<&Vec<f32>> = assigned_msgs
            .iter()
            .filter_map(|m| m.embedding.as_ref())
            .collect();
        let initial_centroid = average_unit_vectors(&vecs).map(Vector::from);
        let color_idx = next_color_idx(thread_count);
        thread_count += 1;

        let latest_ts = assigned_msgs
            .iter()
            .map(|m| m.created_at)
            .max()
            .unwrap_or_else(Utc::now);

        let inserted = match sqlx::query!(
            r#"
            INSERT INTO threads (chat_id, title, summary, centroid, color_idx, message_count, last_message_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id, chat_id, title, summary, color_idx, message_count, last_message_at
            "#,
            chat_id,
            clean_title,
            summary,
            initial_centroid as Option<Vector>,
            i32::from(color_idx),
            i32::try_from(assigned_ids.len()).unwrap_or(1),
            latest_ts
        )
        .fetch_one(&state.db)
        .await
        {
            Ok(row) => row,
            Err(err) => {
                tracing::warn!(%chat_id, error = %err, "failed inserting new thread in digest");
                continue;
            }
        };

        if let Err(err) = sqlx::query!(
            r#"
            UPDATE messages
            SET thread_id = $2
            WHERE id = ANY($1)
            "#,
            &assigned_ids,
            inserted.id
        )
        .execute(&state.db)
        .await
        {
            tracing::warn!(thread_id = %inserted.id, error = %err, "failed assigning messages to new thread");
            continue;
        }

        let thread_dto = ThreadDto {
            id: inserted.id,
            chat_id: inserted.chat_id,
            title: inserted.title,
            summary: inserted.summary,
            color_idx: u8::try_from(inserted.color_idx).unwrap_or(color_idx),
            message_count: u32::try_from(inserted.message_count).unwrap_or(1),
            last_message_at: inserted.last_message_at,
        };
        state
            .ws
            .broadcast_to_users(
                member_ids,
                ServerEvent::ThreadUpdated { thread: thread_dto },
            )
            .await;

        for msg_id in assigned_ids {
            if let Ok(Some(dto)) = messages::fetch_message_dto(&state.db, msg_id).await {
                state
                    .ws
                    .broadcast_to_users(member_ids, ServerEvent::MessageUpdated { message: dto })
                    .await;
            }
        }
    }
}

/// Rejects obvious trivial one-off filler/jokes/mishaps that should never pollute `chat_memories`.
pub fn is_trivial_memory_content(content: &str) -> bool {
    let trimmed = content.trim();
    if trimmed.chars().count() < 8 {
        return true;
    }
    if is_casual_small_talk(trimmed) {
        return true;
    }
    let lower = trimmed.to_lowercase();
    const TRIVIA_PHRASES: &[&str] = &[
        "tripped and fell",
        "saw a funny tiktok",
        "funny tiktok",
        "funny meme",
        "споткнулся и упал",
        "споткнулась и упала",
        "смешной тикток",
        "смешной мем",
        "просто поздоровался",
        "сказал привет",
    ];
    TRIVIA_PHRASES.iter().any(|phrase| lower.contains(phrase))
}

async fn apply_digest_memories(
    state: &AppState,
    chat_id: Uuid,
    member_ids: &[Uuid],
    batch: &[BufferedMessage],
    digest: &ParsedSessionDigest,
) {
    if digest.memories.is_empty() {
        return;
    }

    let msg_map: HashMap<Uuid, &BufferedMessage> = batch.iter().map(|m| (m.id, m)).collect();

    let mut existing: Vec<String> = match sqlx::query!(
        r#"
        SELECT content
        FROM chat_memories
        WHERE chat_id = $1
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows.into_iter().map(|r| r.content).collect(),
        Err(err) => {
            tracing::warn!(%chat_id, error = %err, "failed loading existing memories for digest dedup");
            Vec::new()
        }
    };

    for mem in &digest.memories {
        if is_trivial_memory_content(&mem.content) {
            tracing::debug!(%chat_id, content = %mem.content, "filtered trivial memory item");
            continue;
        }
        if is_duplicate_memory(&existing, &mem.content) {
            continue;
        }

        let explicit_source_msg = mem
            .source_message_id
            .and_then(|id| msg_map.get(&id).copied());
        let source_text = explicit_source_msg.map(|m| m.text.as_str());
        let visibility = enforce_secret_visibility_guard(&mem.content, source_text, mem.visibility);
        let source_msg = explicit_source_msg.or_else(|| batch.last());

        let kind_str = memory_kind_to_str(mem.kind);
        let vis_str = visibility.as_str();
        let created_by = source_msg.map(|m| m.sender_id);
        let source_id = source_msg.map(|m| m.id);

        let inserted = match sqlx::query!(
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
            RETURNING id, chat_id, source_message_id, kind, content, visibility, is_done, due_at, created_at
            "#,
            chat_id,
            source_id,
            kind_str,
            mem.content,
            vis_str,
            mem.due_at,
            created_by
        )
        .fetch_one(&state.db)
        .await
        {
            Ok(row) => row,
            Err(err) => {
                tracing::warn!(%chat_id, error = %err, "failed inserting digest memory");
                continue;
            }
        };

        existing.push(inserted.content.clone());

        let dto = MemoryItemDto {
            id: inserted.id,
            chat_id: inserted.chat_id,
            source_message_id: inserted.source_message_id,
            kind: mem.kind,
            content: inserted.content,
            visibility: MemoryVisibility::from_str_lossy(&inserted.visibility),
            is_done: inserted.is_done,
            due_at: inserted.due_at,
            created_at: inserted.created_at,
        };

        state
            .ws
            .broadcast_to_users(member_ids, ServerEvent::MemoryExtracted { memory: dto })
            .await;
    }
}

async fn apply_relationship_updates(
    state: &AppState,
    chat_id: Uuid,
    member_set: &HashSet<Uuid>,
    digest: &ParsedSessionDigest,
) {
    for rel in &digest.relationship_updates {
        if !member_set.contains(&rel.user_id) || !member_set.contains(&rel.peer_id) {
            continue;
        }
        if let Err(err) = sqlx::query!(
            r#"
            INSERT INTO relationship_contexts (user_id, peer_id, role_label, formality, tone_notes, updated_at)
            VALUES ($1, $2, $3, $4, $5, NOW())
            ON CONFLICT (user_id, peer_id)
            DO UPDATE SET
                role_label = CASE WHEN EXCLUDED.role_label <> '' THEN EXCLUDED.role_label ELSE relationship_contexts.role_label END,
                formality = EXCLUDED.formality,
                tone_notes = CASE WHEN EXCLUDED.tone_notes <> '' THEN EXCLUDED.tone_notes ELSE relationship_contexts.tone_notes END,
                updated_at = NOW()
            "#,
            rel.user_id,
            rel.peer_id,
            rel.role_label,
            rel.formality,
            rel.tone_notes
        )
        .execute(&state.db)
        .await
        {
            tracing::warn!(%chat_id, error = %err, "failed upserting relationship context");
        }
    }
}

/// Checks whether ALL members of `chat_id` are currently offline according to [`crate::ws::WsHub`].
pub async fn are_all_chat_members_offline(state: &AppState, chat_id: Uuid) -> bool {
    let members = chats::chat_member_ids(&state.db, chat_id)
        .await
        .unwrap_or_default();
    if members.is_empty() {
        return false;
    }
    for member_id in members {
        if state.ws.is_user_online(member_id).await {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_state_machine_handles_idle_typing_offline_and_max_buffer() {
        let policy = SessionPolicy {
            idle_secs: 300,
            offline_secs: 120,
            max_messages: 15,
        };

        // Normal message arms Idle timer.
        assert_eq!(
            evaluate_message_arrival(1, policy),
            SessionScheduleDecision::ArmTimer {
                delay_secs: 300,
                mode: SessionTimerMode::Idle,
            }
        );

        // Reaching max buffer flushes immediately.
        assert_eq!(
            evaluate_message_arrival(15, policy),
            SessionScheduleDecision::FlushNow
        );

        // Typing resets idle timer only if messages are buffered.
        assert_eq!(
            evaluate_typing_activity(true, policy),
            SessionScheduleDecision::ArmTimer {
                delay_secs: 300,
                mode: SessionTimerMode::Idle,
            }
        );
        assert_eq!(
            evaluate_typing_activity(false, policy),
            SessionScheduleDecision::NoChange
        );

        // All participants offline accelerates timer from Idle -> Offline once.
        assert_eq!(
            evaluate_all_participants_offline(true, Some(SessionTimerMode::Idle), policy),
            SessionScheduleDecision::ArmTimer {
                delay_secs: 120,
                mode: SessionTimerMode::Offline,
            }
        );
        assert_eq!(
            evaluate_all_participants_offline(true, Some(SessionTimerMode::Offline), policy),
            SessionScheduleDecision::NoChange
        );
        assert_eq!(
            evaluate_all_participants_offline(false, None, policy),
            SessionScheduleDecision::NoChange
        );
    }

    #[test]
    fn placeholder_thread_titles_are_rejected_and_valid_titles_preserved() {
        assert!(is_placeholder_thread_title(""));
        assert!(is_placeholder_thread_title("Тред #1"));
        assert!(is_placeholder_thread_title("тред №4"));
        assert!(is_placeholder_thread_title("Thread #2"));
        assert!(is_placeholder_thread_title("General"));
        assert!(is_placeholder_thread_title("Приветствие"));

        assert!(!is_placeholder_thread_title("Защита диплома"));
        assert!(!is_placeholder_thread_title("Бюджет релиза"));
        assert!(!is_placeholder_thread_title("План на выходные"));
    }

    #[test]
    fn secret_visibility_guard_protects_confidential_messages() {
        assert_eq!(
            enforce_secret_visibility_guard(
                "У меня новый пин-код 4829",
                None,
                MemoryVisibility::Shareable
            ),
            MemoryVisibility::Secret
        );
        assert_eq!(
            enforce_secret_visibility_guard(
                "Пользователь переходит в другую компанию",
                Some("Только никому не говори, я увольняюсь в пятницу"),
                MemoryVisibility::Shareable
            ),
            MemoryVisibility::Secret
        );
        assert_eq!(
            enforce_secret_visibility_guard(
                "Буду в офисе во вторник",
                Some("Я буду в офисе во вторник утром"),
                MemoryVisibility::Shareable
            ),
            MemoryVisibility::Shareable
        );
    }

    #[test]
    fn parse_digest_response_handles_threads_memories_and_relationships() {
        let m1 = Uuid::new_v4();
        let m2 = Uuid::new_v4();
        let m3 = Uuid::new_v4();
        let existing_tid = Uuid::new_v4();
        let u1 = Uuid::new_v4();
        let u2 = Uuid::new_v4();

        let payload = json!({
            "thread_assignments": [
                { "message_id": m1, "thread_id": null, "new_thread": null },
                { "message_id": m2, "thread_id": existing_tid, "new_thread": null },
                {
                    "message_id": m3,
                    "thread_id": null,
                    "new_thread": { "temp_id": "t1", "title": "Защита диплома", "summary": "Обсуждение слайдов защиты." }
                }
            ],
            "memories": [
                {
                    "kind": "fact",
                    "content": "Зарплата повысилась на 20%",
                    "visibility": "secret",
                    "source_message_id": m2
                },
                {
                    "kind": "deadline",
                    "content": "Сдать презентацию к пятнице",
                    "deadline": "2026-12-25T15:00:00Z",
                    "visibility": "shareable",
                    "source_message_id": m3
                }
            ],
            "relationship_updates": [
                {
                    "user_id": u1,
                    "peer_id": u2,
                    "role_label": "colleague",
                    "formality": "polite",
                    "tone_notes": "Дружелюбный рабочий тон на вы"
                }
            ]
        });

        let parsed = parse_digest_response(&payload);
        assert_eq!(parsed.thread_assignments.len(), 3);
        assert_eq!(
            parsed.thread_assignments[0].target,
            ThreadAssignmentTarget::Uncategorized
        );
        assert_eq!(
            parsed.thread_assignments[1].target,
            ThreadAssignmentTarget::Existing(existing_tid)
        );
        assert!(matches!(
            parsed.thread_assignments[2].target,
            ThreadAssignmentTarget::New { ref temp_id, ref title, .. }
            if temp_id == "t1" && title == "Защита диплома"
        ));

        assert_eq!(parsed.memories.len(), 2);
        assert_eq!(parsed.memories[0].visibility, MemoryVisibility::Secret);
        assert_eq!(parsed.memories[1].visibility, MemoryVisibility::Shareable);
        assert!(parsed.memories[1].due_at.is_some());

        assert_eq!(parsed.relationship_updates.len(), 1);
        assert_eq!(parsed.relationship_updates[0].formality, "polite");
    }

    #[test]
    fn parse_digest_response_supports_temp_id_references_via_thread_id_or_shorthand() {
        let m1 = Uuid::new_v4();
        let m2 = Uuid::new_v4();
        let m3 = Uuid::new_v4();
        let payload = json!({
            "thread_assignments": [
                {
                    "message_id": m1,
                    "thread_id": null,
                    "new_thread": { "temp_id": "t1", "title": "Защита диплома", "summary": "Слайды" }
                },
                {
                    "message_id": m2,
                    "thread_id": "t1",
                    "new_thread": null
                },
                {
                    "message_id": m3,
                    "thread_id": null,
                    "new_thread": { "temp_id": "t1" }
                }
            ]
        });

        let parsed = parse_digest_response(&payload);
        assert_eq!(parsed.thread_assignments.len(), 3);
        assert!(matches!(
            parsed.thread_assignments[1].target,
            ThreadAssignmentTarget::New { ref temp_id, .. } if temp_id == "t1"
        ));
        assert!(matches!(
            parsed.thread_assignments[2].target,
            ThreadAssignmentTarget::New { ref temp_id, .. } if temp_id == "t1"
        ));
    }

    #[test]
    fn strict_thread_merge_prevents_merging_unrelated_topics() {
        // Below 0.72: NEVER merge even if words overlap
        assert!(!should_merge_new_thread_into_existing(
            0.65,
            "Встреча в церкви",
            "Встреча завтра церковь",
            None
        ));
        // Unrelated topics at 0.76 (no lexical overlap): MUST NOT merge!
        assert!(!should_merge_new_thread_into_existing(
            0.76,
            "Курсовая по ИИ",
            "Встреча завтра церковь",
            Some("Обсуждали время встречи")
        ));
        // Same topic with matching vocabulary at 0.75: merge cleanly
        assert!(should_merge_new_thread_into_existing(
            0.75,
            "Слайды для диплома",
            "Защита диплома",
            Some("Готовим презентацию и слайды")
        ));
        // Virtually identical semantic vector >= 0.82: merge cleanly
        assert!(should_merge_new_thread_into_existing(
            0.85,
            "Итоговый релиз",
            "Выпуск версии",
            None
        ));
    }

    #[test]
    fn anti_trivia_filter_rejects_filler_mishaps_and_keeps_durable_facts() {
        assert!(is_trivial_memory_content("привет"));
        assert!(is_trivial_memory_content("ok"));
        assert!(is_trivial_memory_content("I tripped and fell today lol"));
        assert!(is_trivial_memory_content("Saw a funny tiktok about cats"));
        assert!(is_trivial_memory_content("Споткнулся и упал по дороге"));

        assert!(!is_trivial_memory_content(
            "AI coursework defense on Monday at 13:00"
        ));
        assert!(!is_trivial_memory_content(
            "Optima card PIN is 8492 — keep private"
        ));
        assert!(!is_trivial_memory_content(
            "Next rabies vaccination shot is on December 30"
        ));
    }
}
