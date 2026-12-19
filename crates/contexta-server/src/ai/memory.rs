//! Live chat memory extraction triggered by commitment/deadline cues or message batch cadence.

use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use contexta_common::{MemoryItemDto, MemoryKind, MemoryVisibility, ServerEvent};
use serde_json::Value;
use uuid::Uuid;

use crate::ai::traits::AiError;
use crate::chats;
use crate::state::AppState;

const MEMORY_SYSTEM_PROMPT: &str = r#"You extract structured chat memories from recent conversation messages.
Return a strict JSON object of the form {"memories": [{"kind": "task"|"decision"|"fact"|"agreement"|"deadline", "content": "...", "deadline": "YYYY-MM-DD or RFC3339 or null", "source_message_id": "<uuid>"}]}.
Only include clear, actionable tasks, decisions, agreements, deadlines, or important facts. Return {"memories": []} if none exist."#;

const COMMITMENT_CUES: &[&str] = &[
    "договорились",
    "договоримся",
    "дедлайн",
    "нужно сделать",
    "надо сделать",
    "сделаю",
    "обещаю",
    "встречаемся",
    "созвон",
    "решили",
    "завтра",
    "послезавтра",
    "todo",
    "to-do",
    "deadline",
    "due by",
    "agreed",
    "decision",
    "action item",
    "will send",
    "remind me",
    "tomorrow",
    "schedule",
];

/// Parsed memory candidate extracted from an LLM JSON response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedMemory {
    pub kind: MemoryKind,
    pub content: String,
    pub due_at: Option<DateTime<Utc>>,
    pub source_message_id: Option<Uuid>,
}

/// Returns `true` if `text` contains commitment/deadline cues (RU/EN keywords, dates, or times).
pub fn has_commitment_cue(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let lower_unicode = text.to_lowercase();

    if COMMITMENT_CUES
        .iter()
        .any(|cue| lower.contains(cue) || lower_unicode.contains(cue))
    {
        return true;
    }

    // Detect explicit HH:MM time or YYYY-MM-DD / DD.MM date tokens.
    for token in text.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if is_time_token(cleaned) || is_date_token(cleaned) {
            return true;
        }
    }

    false
}

fn is_time_token(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() == 5 && bytes[2] == b':' {
        let hh = &s[0..2];
        let mm = &s[3..5];
        if let (Ok(h), Ok(m)) = (hh.parse::<u32>(), mm.parse::<u32>()) {
            return h < 24 && m < 60;
        }
    }
    false
}

fn is_date_token(s: &str) -> bool {
    // YYYY-MM-DD
    if s.len() == 10 && NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() {
        return true;
    }
    // DD.MM or DD.MM.YYYY
    let parts: Vec<&str> = s.split('.').collect();
    if (parts.len() == 2 || parts.len() == 3) && parts[0].len() == 2 && parts[1].len() == 2 {
        if let (Ok(d), Ok(m)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
            return (1..=31).contains(&d) && (1..=12).contains(&m);
        }
    }
    false
}

/// Messages shorter than this (without commitment cues, digits, or URLs) skip LLM memory extraction.
pub const TRIVIAL_MESSAGE_MAX_CHARS: usize = 20;

/// Returns `true` when `text` is too short and casual to warrant an LLM memory extraction call.
pub fn is_trivial_for_memory(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.chars().count() >= TRIVIAL_MESSAGE_MAX_CHARS {
        return false;
    }
    if has_commitment_cue(trimmed) {
        return false;
    }
    if trimmed.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("http://") || lower.contains("https://") {
        return false;
    }
    true
}

/// Decides whether memory extraction should run for the current message to conserve API rate limits.
pub fn should_extract_memory(text: &str, chat_message_count: i64, batch_size: u32) -> bool {
    if has_commitment_cue(text) {
        return true;
    }
    if is_trivial_for_memory(text) {
        return false;
    }
    batch_size > 0 && chat_message_count > 0 && chat_message_count % i64::from(batch_size) == 0
}

pub(crate) fn parse_memory_kind_str(raw: &str) -> Option<MemoryKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "task" | "todo" => Some(MemoryKind::Task),
        "decision" => Some(MemoryKind::Decision),
        "fact" => Some(MemoryKind::Fact),
        "agreement" => Some(MemoryKind::Agreement),
        "deadline" => Some(MemoryKind::Deadline),
        _ => None,
    }
}

pub(crate) fn memory_kind_to_str(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::Decision => "decision",
        MemoryKind::Task => "task",
        MemoryKind::Agreement => "agreement",
        MemoryKind::Fact => "fact",
        MemoryKind::Deadline => "deadline",
    }
}

fn parse_optional_due_at(raw: Option<&str>) -> Option<DateTime<Utc>> {
    let text = raw?.trim();
    if text.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(text) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(date) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        let naive = date.and_hms_opt(0, 0, 0)?;
        return Some(Utc.from_utc_datetime(&naive));
    }
    None
}

/// Parses a JSON array or `{"memories": [...]}` object from an LLM response into [`ExtractedMemory`] items.
pub fn parse_extracted_memories(raw: &Value, default_message_id: Uuid) -> Vec<ExtractedMemory> {
    let entries = if let Some(arr) = raw.as_array() {
        arr
    } else if let Some(arr) = raw.get("memories").and_then(Value::as_array) {
        arr
    } else if let Some(arr) = raw.get("items").and_then(Value::as_array) {
        arr
    } else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for item in entries {
        let Some(kind_str) = item.get("kind").and_then(Value::as_str) else {
            continue;
        };
        let Some(kind) = parse_memory_kind_str(kind_str) else {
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

        let due_at = parse_optional_due_at(
            item.get("deadline")
                .or_else(|| item.get("due_at"))
                .and_then(Value::as_str),
        );

        let source_message_id = item
            .get("source_message_id")
            .and_then(Value::as_str)
            .and_then(|s| Uuid::parse_str(s.trim()).ok())
            .or(Some(default_message_id));

        out.push(ExtractedMemory {
            kind,
            content: content.to_owned(),
            due_at,
            source_message_id,
        });
    }

    out
}

/// Normalizes memory content for case- and whitespace-insensitive deduplication.
pub fn normalize_memory_content(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Returns `true` if `candidate` matches any existing memory content after normalization.
pub fn is_duplicate_memory(existing_contents: &[String], candidate: &str) -> bool {
    let norm = normalize_memory_content(candidate);
    if norm.is_empty() {
        return true;
    }
    existing_contents
        .iter()
        .any(|existing| normalize_memory_content(existing) == norm)
}

/// Runs live chat memory extraction when triggered by commitment cues or the configured batch cadence,
/// deduplicates against existing `chat_memories`, persists new entries, and broadcasts `ServerEvent::MemoryExtracted`.
pub async fn maybe_extract_memories(
    state: &AppState,
    message_id: Uuid,
    chat_id: Uuid,
    sender_id: Uuid,
    content: &str,
) {
    let count = sqlx::query!(
        r#"
        SELECT COUNT(*)::bigint AS "count!"
        FROM messages
        WHERE chat_id = $1
          AND deleted_at IS NULL
          AND kind IN ('text', 'voice')
        "#,
        chat_id
    )
    .fetch_one(&state.db)
    .await
    .map(|r| r.count)
    .unwrap_or(0);

    if !should_extract_memory(content, count, state.ai.config.memory_batch_size) {
        return;
    }

    let recent_rows = match sqlx::query!(
        r#"
        SELECT id, text, transcript
        FROM messages
        WHERE chat_id = $1
          AND deleted_at IS NULL
          AND (text IS NOT NULL OR transcript IS NOT NULL)
        ORDER BY created_at DESC
        LIMIT 12
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            tracing::warn!(%chat_id, error = %err, "failed loading recent messages for memory extraction");
            return;
        }
    };

    let mut lines: Vec<String> = recent_rows
        .into_iter()
        .rev()
        .filter_map(|r| {
            let body = r.text.or(r.transcript)?;
            let trimmed = body.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(format!("[msg_id={}] {}", r.id, trimmed))
            }
        })
        .collect();

    if lines.is_empty() {
        lines.push(format!("[msg_id={message_id}] {content}"));
    }

    let prompt = format!("Recent chat messages:\n{}", lines.join("\n"));

    let raw_json = match state
        .ai
        .llm
        .complete_json(MEMORY_SYSTEM_PROMPT, &prompt)
        .await
    {
        Ok(val) => val,
        Err(AiError::Disabled) => return,
        Err(err) => {
            tracing::warn!(%chat_id, error = %err, "memory extraction LLM call failed");
            return;
        }
    };

    let candidates = parse_extracted_memories(&raw_json, message_id);
    if candidates.is_empty() {
        return;
    }

    let mut existing: Vec<String> = sqlx::query!(
        r#"
        SELECT content
        FROM chat_memories
        WHERE chat_id = $1
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await
    .map(|rows| rows.into_iter().map(|r| r.content).collect())
    .unwrap_or_default();

    let members = chats::chat_member_ids(&state.db, chat_id)
        .await
        .unwrap_or_default();

    for candidate in candidates {
        if is_duplicate_memory(&existing, &candidate.content) {
            continue;
        }

        let kind_str = memory_kind_to_str(candidate.kind);
        let inserted = match sqlx::query!(
            r#"
            INSERT INTO chat_memories (chat_id, source_message_id, kind, content, due_at, created_by)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, chat_id, source_message_id, kind, content, visibility, is_done, due_at, created_at
            "#,
            chat_id,
            candidate.source_message_id,
            kind_str,
            candidate.content,
            candidate.due_at,
            sender_id
        )
        .fetch_one(&state.db)
        .await
        {
            Ok(row) => row,
            Err(err) => {
                tracing::warn!(%chat_id, error = %err, "failed inserting extracted chat memory");
                continue;
            }
        };

        existing.push(inserted.content.clone());

        let dto = MemoryItemDto {
            id: inserted.id,
            chat_id: inserted.chat_id,
            source_message_id: inserted.source_message_id,
            kind: candidate.kind,
            content: inserted.content,
            visibility: MemoryVisibility::from_str_lossy(&inserted.visibility),
            is_done: inserted.is_done,
            due_at: inserted.due_at,
            created_at: inserted.created_at,
        };

        state
            .ws
            .broadcast_to_users(&members, ServerEvent::MemoryExtracted { memory: dto })
            .await;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn commitment_cue_detection_covers_russian_english_dates_and_times() {
        assert!(has_commitment_cue("Договорились, созвон завтра"));
        assert!(has_commitment_cue("Дедлайн по релизу в пятницу"));
        assert!(has_commitment_cue("Нужно сделать миграцию"));
        assert!(has_commitment_cue("TODO: update docs before deadline"));
        assert!(has_commitment_cue("Let's meet at 15:30"));
        assert!(has_commitment_cue("Launch date is 2026-12-20."));
        assert!(has_commitment_cue("Report due 18.12"));

        assert!(!has_commitment_cue("Haha nice meme!"));
        assert!(!has_commitment_cue("How is the weather today?"));
    }

    #[test]
    fn should_extract_memory_triggers_on_cue_or_batch_size_and_skips_trivial_messages() {
        assert!(should_extract_memory("todo: ship feature", 1, 5));
        assert!(should_extract_memory("завтра", 1, 5));

        let substantive = "We discussed the backend architecture updates";
        assert!(!should_extract_memory(substantive, 1, 5));
        assert!(!should_extract_memory(substantive, 4, 5));
        assert!(should_extract_memory(substantive, 5, 5));
        assert!(should_extract_memory(substantive, 10, 5));

        // Short casual messages (< 20 chars without cues/digits/URLs) skip even on batch boundary
        assert!(is_trivial_for_memory("привет"));
        assert!(is_trivial_for_memory("ок, хорошо"));
        assert!(!should_extract_memory("привет", 5, 5));
        assert!(!should_extract_memory("как дела?", 10, 5));
        assert!(!should_extract_memory("just chatting", 5, 5));

        // Short message with digits or URL is not considered trivial
        assert!(!is_trivial_for_memory("встреча в 18"));
        assert!(should_extract_memory("встреча в 18", 5, 5));
    }

    #[test]
    fn parses_extracted_memories_from_array_or_wrapped_object() {
        let fallback_id = Uuid::new_v4();
        let explicit_id = Uuid::new_v4();

        let payload = json!({
            "memories": [
                {
                    "kind": "task",
                    "content": "  Prepare release notes  ",
                    "deadline": "2026-12-20",
                    "source_message_id": explicit_id.to_string()
                },
                {
                    "kind": "decision",
                    "content": "Use OpenRouter Nemotron 3.5"
                },
                {
                    "kind": "unknown_kind",
                    "content": "Should be skipped"
                },
                {
                    "kind": "fact",
                    "content": "   "
                }
            ]
        });

        let parsed = parse_extracted_memories(&payload, fallback_id);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].kind, MemoryKind::Task);
        assert_eq!(parsed[0].content, "Prepare release notes");
        assert!(parsed[0].due_at.is_some());
        assert_eq!(parsed[0].source_message_id, Some(explicit_id));

        assert_eq!(parsed[1].kind, MemoryKind::Decision);
        assert_eq!(parsed[1].source_message_id, Some(fallback_id));
    }

    #[test]
    fn deduplicates_memories_case_and_whitespace_insensitively() {
        let existing = vec!["Ship Stage 3 backend".to_owned()];
        assert!(is_duplicate_memory(&existing, "  ship   stage 3 backend "));
        assert!(!is_duplicate_memory(&existing, "Ship Stage 4 frontend"));
    }
}
