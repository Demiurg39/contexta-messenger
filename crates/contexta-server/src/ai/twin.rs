//! Digital Twin engine supporting Ghost-Text (`Suggest`) drafts and `AutoReply` responses
//! with presence/activity guards, burst debouncing, style mirroring, and strict recursion
//! protection against twin-to-twin reply loops.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use chrono::{DateTime, Utc};
use contexta_common::{MessageDto, ServerEvent, TwinMode};
use serde_json::Value;
use uuid::Uuid;

use crate::ai::traits::AiError;
use crate::chats;
use crate::messages;
use crate::state::AppState;
use crate::twin::parse_twin_mode;

/// If the target user sent a human message in this chat within this many seconds,
/// suppress `AutoReply` because the user is actively chatting right now.
pub const USER_ACTIVE_GUARD_SECS: i64 = 90;

/// Maximum number of recent human-sent messages fetched to infer the user's texting style.
pub const USER_STYLE_SAMPLE_LIMIT: i64 = 15;

const TWIN_SYSTEM_PROMPT: &str = r#"You are a user's Digital Twin replying in a private messenger AS THAT USER (never as an AI assistant).
CRITICAL RULES:
1. ZERO HALLUCINATION & STRICT GROUNDING:
   - NEVER invent, guess, or fabricate facts, names of places/cafes/restaurants/people, addresses, dates, times, prices, links, or promises that are NOT explicitly stated in the provided "Chat memories" or "Recent conversation".
   - If the incoming message asks for a specific fact, name, place, address, date, time, or personal detail that is NOT in the provided context (for example: "Как называется та кафешка?", "Во сколько встреча?", "Какой адрес?"), you MUST abstain with {"should_reply": false, "reply": null} rather than guessing or making anything up.
2. Language: Match the exact language of the conversation 100% (if the chat is in Russian, write ONLY natural Russian — NEVER mix English words like "productively", "actually", or "basically" into Russian).
3. Style & Brevity: Closely mirror the user's real texting habits from their style summary and message examples (capitalization, punctuation, casual tone, emoji habits). Keep replies short: 1 to 2 brief sentences max, matching the user's typical message length.
4. Zero AI Clichés: NEVER sound like an AI assistant or customer support bot. Strictly FORBIDDEN phrases and patterns: "Я могу рассказать много нового", "полезные фишки", "Чем могу помочь?", "Отличный вопрос!", "Рад помочь", overly polite/enthusiastic filler, or long lists.
5. Abstention: Reply ONLY if you can answer truthfully and naturally using the provided conversation history, chat memories, and persona instructions. If a personal decision or missing fact is required, abstain with {"should_reply": false, "reply": null}.
6. Output strict JSON ONLY: {"should_reply": true, "reply": "..."} or {"should_reply": false, "reply": null}."#;

/// Maximum debounce delay in milliseconds for Ghost-Text (`Suggest`) mode so drafts feel responsive.
pub const SUGGEST_MAX_DEBOUNCE_MS: u64 = 1_000;

static DEBOUNCE_GENERATIONS: OnceLock<Mutex<HashMap<(Uuid, Uuid), u64>>> = OnceLock::new();

fn next_debounce_generation(chat_id: Uuid, target_user_id: Uuid) -> u64 {
    let map = DEBOUNCE_GENERATIONS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    let entry = guard.entry((chat_id, target_user_id)).or_insert(0);
    *entry = entry.wrapping_add(1);
    *entry
}

fn is_latest_debounce_generation(chat_id: Uuid, target_user_id: Uuid, gen: u64) -> bool {
    let map = DEBOUNCE_GENERATIONS.get_or_init(|| Mutex::new(HashMap::new()));
    let guard = map.lock().unwrap_or_else(|e| e.into_inner());
    guard.get(&(chat_id, target_user_id)).copied() == Some(gen)
}

/// Parsed structured decision returned by the Digital Twin LLM prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwinDecision {
    pub should_reply: bool,
    pub reply: Option<String>,
}

/// Basic texting style statistics computed from a user's recent human-sent messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserStyleProfile {
    pub sample_count: usize,
    pub avg_char_len: usize,
    pub mostly_lowercase: bool,
    pub uses_terminal_punctuation: bool,
    pub uses_emoji: bool,
}

impl UserStyleProfile {
    /// Formats a concise human-readable style summary for the Digital Twin prompt.
    pub fn format_summary(&self) -> String {
        if self.sample_count == 0 {
            return "no prior messages yet; keep reply casual, brief, and natural".to_owned();
        }
        let casing = if self.mostly_lowercase {
            "usually starts lowercase"
        } else {
            "usually capitalizes sentences"
        };
        let punct = if self.uses_terminal_punctuation {
            "uses ending punctuation"
        } else {
            "often omits trailing periods"
        };
        let emoji = if self.uses_emoji {
            "uses emoji/emoticons"
        } else {
            "rarely or never uses emoji"
        };
        format!(
            "typical length ~{} chars; {}; {}; {}",
            self.avg_char_len, casing, punct, emoji
        )
    }
}

fn contains_emoji_or_emoticon(text: &str) -> bool {
    if text.contains(":)") || text.contains(":(") || text.contains(";)") || text.contains("))") {
        return true;
    }
    text.chars().any(|c| {
        let cp = c as u32;
        (0x1F300..=0x1FAFF).contains(&cp) || (0x2600..=0x27BF).contains(&cp)
    })
}

/// Computes basic texting style stats from up to 15 of a user's own sent messages.
pub fn analyze_user_style(samples: &[String]) -> UserStyleProfile {
    let non_empty: Vec<&str> = samples
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    if non_empty.is_empty() {
        return UserStyleProfile {
            sample_count: 0,
            avg_char_len: 0,
            mostly_lowercase: false,
            uses_terminal_punctuation: false,
            uses_emoji: false,
        };
    }

    let count = non_empty.len();
    let total_chars: usize = non_empty.iter().map(|s| s.chars().count()).sum();
    let avg_char_len = (total_chars / count).max(1);

    let mut alpha_starts = 0usize;
    let mut lowercase_starts = 0usize;
    let mut terminal_punct = 0usize;
    let mut emoji_msgs = 0usize;

    for msg in &non_empty {
        if let Some(first_alpha) = msg.chars().find(|c| c.is_alphabetic()) {
            alpha_starts += 1;
            if first_alpha.is_lowercase() {
                lowercase_starts += 1;
            }
        }
        if msg.ends_with(['.', '!', '?']) {
            terminal_punct += 1;
        }
        if contains_emoji_or_emoticon(msg) {
            emoji_msgs += 1;
        }
    }

    UserStyleProfile {
        sample_count: count,
        avg_char_len,
        mostly_lowercase: alpha_starts > 0 && lowercase_starts * 10 >= alpha_starts * 6,
        uses_terminal_punctuation: terminal_punct * 2 >= count,
        uses_emoji: emoji_msgs * 5 >= count,
    }
}

/// Returns `true` if the target user sent a human message in this chat within `guard_secs`.
pub fn is_user_recently_active(
    last_human_sent_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
    guard_secs: i64,
) -> bool {
    let Some(last_sent) = last_human_sent_at else {
        return false;
    };
    let elapsed = now.signed_duration_since(last_sent).num_seconds();
    elapsed >= 0 && elapsed < guard_secs
}

/// Recursion guard: always skips Digital Twin processing for messages already sent by a twin.
pub fn should_skip_twin_for_message(sent_by_twin: bool) -> bool {
    sent_by_twin
}

/// Parses a Digital Twin LLM JSON response `{ should_reply, reply }`.
pub fn parse_twin_decision(raw: &Value) -> TwinDecision {
    let should_reply = raw
        .get("should_reply")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let reply = raw
        .get("reply")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    if should_reply && reply.is_some() {
        TwinDecision {
            should_reply: true,
            reply,
        }
    } else {
        TwinDecision {
            should_reply: false,
            reply: None,
        }
    }
}

async fn is_latest_incoming_peer_message(
    state: &AppState,
    chat_id: Uuid,
    target_user_id: Uuid,
    message_id: Uuid,
) -> bool {
    let latest = sqlx::query!(
        r#"
        SELECT id
        FROM messages
        WHERE chat_id = $1
          AND sender_id <> $2
          AND sent_by_twin = FALSE
          AND deleted_at IS NULL
        ORDER BY created_at DESC, id DESC
        LIMIT 1
        "#,
        chat_id,
        target_user_id
    )
    .fetch_optional(&state.db)
    .await;

    match latest {
        Ok(Some(row)) => row.id == message_id,
        Ok(None) => false,
        Err(_) => true,
    }
}

async fn target_user_last_human_message_at(
    state: &AppState,
    chat_id: Uuid,
    target_user_id: Uuid,
) -> Option<DateTime<Utc>> {
    sqlx::query!(
        r#"
        SELECT created_at
        FROM messages
        WHERE chat_id = $1
          AND sender_id = $2
          AND sent_by_twin = FALSE
          AND deleted_at IS NULL
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        chat_id,
        target_user_id
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten()
    .map(|row| row.created_at)
}

/// Evaluates Digital Twin suggestions/auto-replies for all opted-in recipients of `msg`.
pub async fn process_digital_twin(state: &AppState, msg: &MessageDto, content: &str) {
    if should_skip_twin_for_message(msg.sent_by_twin) {
        tracing::debug!(message_id = %msg.id, "skipping digital twin for sent_by_twin message");
        return;
    }

    let trimmed = content.trim();
    if trimmed.is_empty() {
        return;
    }

    let candidates = match sqlx::query!(
        r#"
        SELECT
            cm.user_id,
            ts.mode,
            ts.persona_prompt
        FROM chat_members cm
        INNER JOIN twin_settings ts ON ts.user_id = cm.user_id
        WHERE cm.chat_id = $1
          AND cm.user_id <> $2
          AND cm.twin_enabled = TRUE
          AND ts.enabled = TRUE
          AND ts.mode IN ('suggest', 'auto_reply')
        "#,
        msg.chat_id,
        msg.sender_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            tracing::warn!(chat_id = %msg.chat_id, error = %err, "failed querying digital twin recipients");
            return;
        }
    };

    if candidates.is_empty() {
        return;
    }

    let memory_rows = sqlx::query!(
        r#"
        SELECT kind, content
        FROM chat_memories
        WHERE chat_id = $1
        ORDER BY created_at DESC
        LIMIT 8
        "#,
        msg.chat_id
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let memory_lines: Vec<String> = memory_rows
        .into_iter()
        .map(|m| format!("- [{}] {}", m.kind, m.content))
        .collect();

    let all_members = chats::chat_member_ids(&state.db, msg.chat_id)
        .await
        .unwrap_or_default();

    let debounce_ms = state.ai.config.twin_debounce_ms;

    for candidate in candidates {
        let Ok(mode) = parse_twin_mode(&candidate.mode) else {
            continue;
        };
        if mode == TwinMode::Off {
            continue;
        }

        // Fast pre-check: if a newer incoming peer message already arrived, skip before sleeping.
        if !is_latest_incoming_peer_message(state, msg.chat_id, candidate.user_id, msg.id).await {
            tracing::debug!(
                chat_id = %msg.chat_id,
                user_id = %candidate.user_id,
                message_id = %msg.id,
                "skipping digital twin: newer incoming peer message already exists"
            );
            continue;
        }

        // Debounce rapid bursts per (chat_id, target_user_id) so multiple consecutive messages
        // are read together in a single LLM call. Keep Suggest (Ghost-Text) mode snappy.
        let effective_debounce_ms = match mode {
            TwinMode::Suggest => debounce_ms.min(SUGGEST_MAX_DEBOUNCE_MS),
            TwinMode::AutoReply | TwinMode::Off => debounce_ms,
        };
        let generation = next_debounce_generation(msg.chat_id, candidate.user_id);
        if effective_debounce_ms > 0 {
            tokio::time::sleep(Duration::from_millis(effective_debounce_ms)).await;
        }
        if !is_latest_debounce_generation(msg.chat_id, candidate.user_id, generation)
            || !is_latest_incoming_peer_message(state, msg.chat_id, candidate.user_id, msg.id).await
        {
            tracing::debug!(
                chat_id = %msg.chat_id,
                user_id = %candidate.user_id,
                message_id = %msg.id,
                "skipping digital twin after debounce: superseded by newer message"
            );
            continue;
        }

        // Presence/activity guard: if target user actively sent a human message in this chat
        // within the last 90 seconds, suppress AutoReply (Suggest/GhostText still allowed).
        if mode == TwinMode::AutoReply {
            let last_active =
                target_user_last_human_message_at(state, msg.chat_id, candidate.user_id).await;
            if is_user_recently_active(last_active, Utc::now(), USER_ACTIVE_GUARD_SECS) {
                tracing::debug!(
                    chat_id = %msg.chat_id,
                    user_id = %candidate.user_id,
                    "skipping digital twin AutoReply: user sent a message within last 90s"
                );
                continue;
            }
        }

        // Reload recent chat context AFTER debounce so consecutive burst messages are read together.
        let recent_chat_rows = sqlx::query!(
            r#"
            SELECT sender_id, text, transcript
            FROM messages
            WHERE chat_id = $1
              AND deleted_at IS NULL
              AND (text IS NOT NULL OR transcript IS NOT NULL)
            ORDER BY created_at DESC
            LIMIT 12
            "#,
            msg.chat_id
        )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

        let chat_context: Vec<String> = recent_chat_rows
            .into_iter()
            .rev()
            .filter_map(|r| {
                let body = r.text.or(r.transcript)?;
                let t = body.trim();
                if t.is_empty() {
                    None
                } else {
                    let speaker = if r.sender_id == candidate.user_id {
                        "Me"
                    } else {
                        "Peer"
                    };
                    Some(format!("{speaker}: {t}"))
                }
            })
            .collect();

        let style_rows = sqlx::query!(
            r#"
            SELECT text
            FROM messages
            WHERE sender_id = $1
              AND deleted_at IS NULL
              AND sent_by_twin = FALSE
              AND text IS NOT NULL
            ORDER BY created_at DESC
            LIMIT $2
            "#,
            candidate.user_id,
            USER_STYLE_SAMPLE_LIMIT
        )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

        let style_examples: Vec<String> = style_rows
            .into_iter()
            .filter_map(|r| r.text)
            .filter(|s| !s.trim().is_empty())
            .collect();
        let style_profile = analyze_user_style(&style_examples);

        let mode_instruction = match mode {
            TwinMode::AutoReply => {
                "Mode: AutoReply (message will be sent automatically — strictly abstain with should_reply=false if ANY requested fact, name, place, or time is missing from the context above)."
            }
            TwinMode::Suggest | TwinMode::Off => {
                "Mode: GhostText Suggest (draft will be shown as a suggestion for the user — keep it grounded in the context above and never invent missing names, places, dates, or promises)."
            }
        };

        let prompt = format!(
            "{}\n\nPersona instructions: {}\n\nUser texting style stats: {}\n\nUser's own recent messages (mimic this tone & brevity):\n{}\n\nChat memories:\n{}\n\nRecent conversation (oldest to newest):\n{}\n\nLatest incoming message to reply to:\n{}",
            mode_instruction,
            if candidate.persona_prompt.trim().is_empty() {
                "Be casual, brief, and natural like a real person texting."
            } else {
                candidate.persona_prompt.as_str()
            },
            style_profile.format_summary(),
            if style_examples.is_empty() {
                "(none)".to_owned()
            } else {
                style_examples.join("\n")
            },
            if memory_lines.is_empty() {
                "(none)".to_owned()
            } else {
                memory_lines.join("\n")
            },
            chat_context.join("\n"),
            trimmed
        );

        let raw_json = match state
            .ai
            .llm
            .complete_json(TWIN_SYSTEM_PROMPT, &prompt)
            .await
        {
            Ok(val) => val,
            Err(AiError::Disabled) => return,
            Err(err) => {
                tracing::warn!(user_id = %candidate.user_id, error = %err, "digital twin LLM call failed");
                continue;
            }
        };

        let decision = parse_twin_decision(&raw_json);
        let Some(reply_text) = decision.reply.filter(|_| decision.should_reply) else {
            continue;
        };

        match mode {
            TwinMode::Suggest => {
                state
                    .ws
                    .send_to_user(
                        candidate.user_id,
                        ServerEvent::TwinDraftSuggested {
                            chat_id: msg.chat_id,
                            suggested_text: reply_text,
                        },
                    )
                    .await;
            }
            TwinMode::AutoReply => {
                if let Some(sent) = persist_twin_reply(
                    state,
                    msg.chat_id,
                    candidate.user_id,
                    msg.thread_id,
                    &reply_text,
                )
                .await
                {
                    state
                        .ws
                        .broadcast_to_users(
                            &all_members,
                            ServerEvent::MessageReceived { message: sent },
                        )
                        .await;
                }
            }
            TwinMode::Off => {}
        }
    }
}

async fn persist_twin_reply(
    state: &AppState,
    chat_id: Uuid,
    twin_owner_id: Uuid,
    thread_id: Option<Uuid>,
    text: &str,
) -> Option<MessageDto> {
    let inserted = match sqlx::query!(
        r#"
        INSERT INTO messages (
            chat_id,
            sender_id,
            thread_id,
            kind,
            text,
            sent_by_twin,
            delivery_status
        )
        VALUES ($1, $2, $3, 'text', $4, TRUE, 'sent')
        RETURNING id
        "#,
        chat_id,
        twin_owner_id,
        thread_id,
        text
    )
    .fetch_one(&state.db)
    .await
    {
        Ok(row) => row,
        Err(err) => {
            tracing::warn!(%chat_id, %twin_owner_id, error = %err, "failed inserting twin auto-reply message");
            return None;
        }
    };

    let _ = sqlx::query!(
        r#"
        UPDATE chats
        SET updated_at = NOW()
        WHERE id = $1
        "#,
        chat_id
    )
    .execute(&state.db)
    .await;

    messages::fetch_message_dto(&state.db, inserted.id)
        .await
        .ok()
        .flatten()
}

/// Runs background style reflection over recent `twin_feedback` entries (implemented in Stage A).
pub async fn run_style_reflection(_state: &AppState, _user_id: Uuid) {}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn recursion_guard_skips_twin_originated_messages() {
        assert!(should_skip_twin_for_message(true));
        assert!(!should_skip_twin_for_message(false));
    }

    #[test]
    fn parse_twin_decision_handles_reply_and_abstention() {
        let yes = parse_twin_decision(&json!({
            "should_reply": true,
            "reply": "  I'll be there at 3pm!  "
        }));
        assert!(yes.should_reply);
        assert_eq!(yes.reply.as_deref(), Some("I'll be there at 3pm!"));

        let abstain = parse_twin_decision(&json!({
            "should_reply": false,
            "reply": "ignored"
        }));
        assert!(!abstain.should_reply);
        assert!(abstain.reply.is_none());

        let blank = parse_twin_decision(&json!({
            "should_reply": true,
            "reply": "   "
        }));
        assert!(!blank.should_reply);
        assert!(blank.reply.is_none());
    }

    #[test]
    fn user_activity_guard_blocks_auto_reply_within_90_seconds() {
        let now = Utc::now();
        assert!(!is_user_recently_active(None, now, USER_ACTIVE_GUARD_SECS));
        assert!(is_user_recently_active(
            Some(now - chrono::Duration::seconds(30)),
            now,
            USER_ACTIVE_GUARD_SECS
        ));
        assert!(is_user_recently_active(
            Some(now - chrono::Duration::seconds(89)),
            now,
            USER_ACTIVE_GUARD_SECS
        ));
        assert!(!is_user_recently_active(
            Some(now - chrono::Duration::seconds(90)),
            now,
            USER_ACTIVE_GUARD_SECS
        ));
        assert!(!is_user_recently_active(
            Some(now - chrono::Duration::seconds(300)),
            now,
            USER_ACTIVE_GUARD_SECS
        ));
    }

    #[test]
    fn analyze_user_style_detects_casing_punctuation_emoji_and_length() {
        let casual_samples = vec![
            "привет, скоро буду)".to_owned(),
            "ок, договорились".to_owned(),
            "ага ща гляну 👍".to_owned(),
            "норм идея".to_owned(),
        ];
        let profile = analyze_user_style(&casual_samples);
        assert_eq!(profile.sample_count, 4);
        assert!(profile.mostly_lowercase);
        assert!(!profile.uses_terminal_punctuation);
        assert!(profile.uses_emoji);
        assert!(profile.avg_char_len >= 10 && profile.avg_char_len <= 20);
        assert!(profile.format_summary().contains("starts lowercase"));

        let formal_samples = vec![
            "Добрый день, коллеги.".to_owned(),
            "Отправлю отчёт к вечеру.".to_owned(),
        ];
        let formal = analyze_user_style(&formal_samples);
        assert!(!formal.mostly_lowercase);
        assert!(formal.uses_terminal_punctuation);
        assert!(!formal.uses_emoji);
    }

    #[test]
    fn twin_system_prompt_forbids_hallucinations_ai_cliches_and_english_mixing() {
        assert!(TWIN_SYSTEM_PROMPT.contains("ZERO HALLUCINATION"));
        assert!(TWIN_SYSTEM_PROMPT.contains("NEVER invent"));
        assert!(TWIN_SYSTEM_PROMPT.contains("Как называется та кафешка?"));
        assert!(TWIN_SYSTEM_PROMPT.contains("Russian"));
        assert!(TWIN_SYSTEM_PROMPT.contains("Чем могу помочь?"));
        assert!(TWIN_SYSTEM_PROMPT.contains("1 to 2"));
    }
}
