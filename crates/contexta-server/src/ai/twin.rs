//! Presence-driven, privacy-safe, gender-aware Digital Twin engine with Three-Layer Context,
//! SQL-enforced cross-chat secret isolation, simultaneous Ghost-Text + Offline AutoReply,
//! zero-hallucination owner handoff (`TwinNeedsOwner`), and implicit feedback style reflection.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use contexta_common::{MessageDto, ServerEvent, TwinMode, UserGender};
use serde_json::{json, Value};
use sqlx::PgPool;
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

/// Maximum number of accepted feedback examples included in Layer 1 context.
pub const ACCEPTED_FEEDBACK_LIMIT: i64 = 5;

const TWIN_SYSTEM_PROMPT: &str = r#"You are a user's Digital Twin replying in a private messenger AS THAT USER (never as an AI assistant).
CRITICAL RULES:
1. ZERO HALLUCINATION & STRICT GROUNDING:
   - NEVER invent, guess, or fabricate facts, names of places/cafes/restaurants/people, addresses, dates, times, prices, links, or promises that are NOT explicitly stated in the provided Layer 1/2/3 context or "Recent conversation".
   - If the incoming message asks for a specific fact, name, place, address, date, time, or personal decision that is NOT in the provided context (for example: "Как называется та кафешка?", "Во сколько встреча?", "Какой адрес?"), you MUST abstain with:
     {"should_reply": false, "reply": null, "needs_owner": true, "handoff_reason": "<short reason in conversation language>"}
   - NEVER guess or fabricate a placeholder name!
2. GRAMMATICAL GENDER ACCURACY:
   - Strictly obey the provided Owner Gender (for first-person verb/adjective agreement like "я сделал" vs "я сделала", "я рад" vs "я рада") AND Peer Gender (when addressing the peer like "ты сделал" vs "ты сделала", "ты успел" vs "ты успела", "ты готова" vs "ты готов").
   - If a gender is "unspecified", use natural gender-neutral phrasing.
3. LANGUAGE & STYLE:
   - Match the exact language of the conversation 100% (if the chat is in Russian, write ONLY clean standard Russian Cyrillic words — NEVER mix English, Polish, Vietnamese, or any non-Russian words/characters into Russian).
   - Closely mirror the owner's texting style, persona rules, accepted examples, and relationship formality/tone with this peer.
   - Keep replies brief and natural: 1 to 2 short sentences max.
4. ZERO AI CLICHÉS:
   - NEVER sound like an AI assistant or customer support bot. Strictly FORBIDDEN: "Я могу рассказать много нового", "полезные фишки", "Чем могу помочь?", "Отличный вопрос!", "Рад помочь", overly polite filler, or bulleted lists.
5. PRIVACY & CROSS-CHAT FACTS:
   - You may freely use the current chat's memories and the explicitly provided "Shareable facts from other chats". Never mention anything outside the supplied context.
6. OUTPUT STRICT JSON ONLY:
   {"should_reply": true, "reply": "...", "needs_owner": false, "handoff_reason": null}
   OR when abstaining:
   {"should_reply": false, "reply": null, "needs_owner": true, "handoff_reason": "..."}"#;

const STYLE_REFLECTION_SYSTEM_PROMPT: &str = r#"You are Contexta's Digital Twin Style Coach.
Compare the user's recent Ghost-Text feedback (accepted, edited, and dismissed drafts vs what the user actually wrote) alongside existing style rules.
Distill concise, actionable writing style rules in 3 to 6 short bullet points describing how the user actually writes (length, casing, punctuation, formality, phrasing preferences, and what to avoid).
Return strict JSON ONLY: {"style_rules": "..."}"#;

type SingleFlightLockMap = Mutex<HashMap<(Uuid, Uuid), Arc<tokio::sync::Mutex<()>>>>;

static DEBOUNCE_GENERATIONS: OnceLock<Mutex<HashMap<(Uuid, Uuid), u64>>> = OnceLock::new();
static SINGLE_FLIGHT_LOCKS: OnceLock<SingleFlightLockMap> = OnceLock::new();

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

fn single_flight_lock(chat_id: Uuid, target_user_id: Uuid) -> Arc<tokio::sync::Mutex<()>> {
    let map = SINGLE_FLIGHT_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(
        guard
            .entry((chat_id, target_user_id))
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))),
    )
}

/// Returns `true` if the Digital Twin for `target_user_id` has ALREADY posted a `sent_by_twin = true`
/// reply at or after the latest non-deleted peer message in `chat_id`.
async fn has_twin_replied_after_latest_peer(
    db: &PgPool,
    chat_id: Uuid,
    target_user_id: Uuid,
) -> bool {
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM messages twin_m
            WHERE twin_m.chat_id = $1
              AND twin_m.sender_id = $2
              AND twin_m.sent_by_twin = TRUE
              AND twin_m.deleted_at IS NULL
              AND twin_m.created_at >= COALESCE(
                  (
                      SELECT MAX(peer_m.created_at)
                      FROM messages peer_m
                      WHERE peer_m.chat_id = $1
                        AND peer_m.sender_id <> $2
                        AND peer_m.deleted_at IS NULL
                  ),
                  '-infinity'::timestamptz
              )
        ) AS "already_replied!"
        "#,
        chat_id,
        target_user_id
    )
    .fetch_one(db)
    .await
    .unwrap_or(false)
}

/// Presence-driven delivery route chosen for a Digital Twin candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TwinRoute {
    /// User is online -> generate a private Ghost-Text draft (`TwinDraftSuggested`).
    GhostText,
    /// User is offline -> wait remaining offline grace delay, emit typing, and post `AutoReply`.
    AutoReply { wait_before_send: Duration },
    /// Neither mode applies for the user's current presence state.
    Skip,
}

/// Pure presence-routing decision function enabling simultaneous Ghost-Text (online) and
/// Auto-Reply (offline) while staying backward-compatible with legacy `mode` settings.
pub fn resolve_presence_route(
    mode: TwinMode,
    ghost_text_enabled: bool,
    auto_reply_when_offline: bool,
    is_online: bool,
    offline_since: Option<Instant>,
    now: Instant,
    offline_delay_secs: u64,
) -> TwinRoute {
    let wants_ghost = ghost_text_enabled || mode == TwinMode::Suggest;
    let wants_auto = auto_reply_when_offline || mode == TwinMode::AutoReply;

    if mode == TwinMode::Off && !ghost_text_enabled && !auto_reply_when_offline {
        return TwinRoute::Skip;
    }

    if is_online {
        if wants_ghost {
            TwinRoute::GhostText
        } else {
            TwinRoute::Skip
        }
    } else if wants_auto {
        let required = Duration::from_secs(offline_delay_secs);
        let wait_before_send = match offline_since {
            Some(disconnected_at) => {
                let elapsed = now.saturating_duration_since(disconnected_at);
                required.saturating_sub(elapsed)
            }
            // Offline since before server startup (already beyond offline delay).
            None => Duration::ZERO,
        };
        TwinRoute::AutoReply { wait_before_send }
    } else {
        TwinRoute::Skip
    }
}

/// Parsed structured decision returned by the Digital Twin LLM prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwinDecision {
    pub should_reply: bool,
    pub reply: Option<String>,
    pub needs_owner: bool,
    pub handoff_reason: Option<String>,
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

    let sample_count = non_empty.len();
    let total_chars: usize = non_empty.iter().map(|s| s.chars().count()).sum();
    let avg_char_len = (total_chars / sample_count).max(1);

    let mut alpha_started = 0usize;
    let mut lower_started = 0usize;
    let mut terminal_punct = 0usize;
    let mut emoji_msgs = 0usize;

    for msg in &non_empty {
        if let Some(first_alpha) = msg.chars().find(|c| c.is_alphabetic()) {
            alpha_started += 1;
            if first_alpha.is_lowercase() {
                lower_started += 1;
            }
        }
        if msg.ends_with('.') || msg.ends_with('!') || msg.ends_with('?') {
            terminal_punct += 1;
        }
        if contains_emoji_or_emoticon(msg) {
            emoji_msgs += 1;
        }
    }

    UserStyleProfile {
        sample_count,
        avg_char_len,
        mostly_lowercase: alpha_started > 0 && lower_started * 2 >= alpha_started,
        uses_terminal_punctuation: terminal_punct * 2 >= sample_count,
        uses_emoji: emoji_msgs * 4 >= sample_count,
    }
}

/// Returns `true` when the target user sent a human message in this chat within `guard_secs`
/// of `now`, indicating they are actively participating and `AutoReply` should stand down.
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

/// Recursion guard: returns `true` when Digital Twin processing must be skipped completely.
pub fn should_skip_twin_for_message(sent_by_twin: bool) -> bool {
    sent_by_twin
}

/// Parses `{ "should_reply": bool, "reply": Option<String>, "needs_owner": bool, "handoff_reason": Option<String> }`.
pub fn parse_twin_decision(value: &Value) -> TwinDecision {
    let should_reply = value
        .get("should_reply")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let reply = value
        .get("reply")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let handoff_reason = value
        .get("handoff_reason")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let needs_owner = value
        .get("needs_owner")
        .and_then(Value::as_bool)
        .unwrap_or(!should_reply && handoff_reason.is_some());

    if should_reply {
        if let Some(text) = reply {
            return TwinDecision {
                should_reply: true,
                reply: Some(text),
                needs_owner: false,
                handoff_reason: None,
            };
        }
    }

    TwinDecision {
        should_reply: false,
        reply: None,
        needs_owner,
        handoff_reason,
    }
}

/// Formats explicit Russian/general grammatical gender guidance for owner and peer.
pub fn format_gender_guidance(owner_gender: UserGender, peer_gender: UserGender) -> String {
    let owner_rule = match owner_gender {
        UserGender::Male => "Owner is MALE (in Russian use masculine first-person forms: «я сделал», «я рад», «я был», «я готов»).",
        UserGender::Female => "Owner is FEMALE (in Russian use feminine first-person forms: «я сделала», «я рада», «я была», «я готова»).",
        UserGender::Other | UserGender::Unspecified => "Owner gender is UNSPECIFIED (use natural gender-neutral self-reference).",
    };
    let peer_rule = match peer_gender {
        UserGender::Male => "Peer is MALE (in Russian address peer in masculine forms: «ты сделал», «ты успел», «ты рад», «ты готов»).",
        UserGender::Female => "Peer is FEMALE (in Russian address peer in feminine forms: «ты сделала», «ты успела», «ты рада», «ты готова»).",
        UserGender::Other | UserGender::Unspecified => "Peer gender is UNSPECIFIED (use natural gender-neutral addressing).",
    };
    format!("{owner_rule}\n{peer_rule}")
}

/// Cross-chat memory row guaranteed by SQL to have `visibility = 'shareable'`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareableMemoryRow {
    pub kind: String,
    pub content: String,
    pub due_at: Option<DateTime<Utc>>,
}

/// Strictly SQL-enforced cross-chat memory query: ONLY rows with `visibility = 'shareable'` from
/// other chats the user belongs to are ever retrieved. `chat_only` and `secret` memories from
/// other chats never leave PostgreSQL.
pub async fn fetch_cross_chat_shareable_memories(
    db: &PgPool,
    user_id: Uuid,
    current_chat_id: Uuid,
) -> Result<Vec<ShareableMemoryRow>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"
        SELECT m.kind, m.content, m.due_at
        FROM chat_memories m
        INNER JOIN chat_members cm ON cm.chat_id = m.chat_id
        WHERE cm.user_id = $1
          AND m.chat_id <> $2
          AND m.visibility = 'shareable'
        ORDER BY m.created_at DESC
        LIMIT 10
        "#,
        user_id,
        current_chat_id
    )
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| ShareableMemoryRow {
            kind: r.kind,
            content: r.content,
            due_at: r.due_at,
        })
        .collect())
}

/// Evaluates eligible Digital Twin recipients for `incoming` using presence-driven dual-mode
/// routing, burst debouncing, Three-Layer Context, SQL secret isolation, and zero-hallucination
/// owner handoff.
pub async fn process_digital_twin(state: &AppState, incoming: &MessageDto, text: &str) {
    // Immediate recursion guard: twin-authored messages NEVER trigger another twin.
    if should_skip_twin_for_message(incoming.sent_by_twin) {
        return;
    }
    if text.trim().is_empty() {
        return;
    }

    let candidates = match sqlx::query!(
        r#"
        SELECT
            cm.user_id,
            ts.mode,
            ts.ghost_text_enabled,
            ts.auto_reply_when_offline,
            ts.persona_prompt,
            ts.auto_reply_delay_secs
        FROM chat_members cm
        INNER JOIN twin_settings ts ON ts.user_id = cm.user_id
        WHERE cm.chat_id = $1
          AND cm.user_id <> $2
          AND cm.twin_enabled = TRUE
          AND ts.enabled = TRUE
        "#,
        incoming.chat_id,
        incoming.sender_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            tracing::warn!(chat_id = %incoming.chat_id, error = %err, "failed querying digital twin candidates");
            return;
        }
    };

    if candidates.is_empty() {
        return;
    }

    for candidate in candidates {
        let Ok(mode) = parse_twin_mode(&candidate.mode) else {
            continue;
        };
        let target_user_id = candidate.user_id;

        let is_online = state.ws.is_user_online(target_user_id).await;
        let offline_since = state.ws.offline_since(target_user_id).await;
        let route = resolve_presence_route(
            mode,
            candidate.ghost_text_enabled,
            candidate.auto_reply_when_offline,
            is_online,
            offline_since,
            Instant::now(),
            state.ai.config.twin_offline_delay_secs,
        );

        if route == TwinRoute::Skip {
            continue;
        }

        // Per-(chat_id, target_user_id) burst debouncing: a burst of 3 rapid messages yields ONE LLM call.
        let gen = next_debounce_generation(incoming.chat_id, target_user_id);
        let debounce_ms = state.ai.config.twin_debounce_ms;
        if debounce_ms > 0 {
            tokio::time::sleep(Duration::from_millis(debounce_ms)).await;
            if !is_latest_debounce_generation(incoming.chat_id, target_user_id, gen) {
                tracing::debug!(
                    chat_id = %incoming.chat_id,
                    user_id = %target_user_id,
                    "superseded by newer burst message; skipping stale twin evaluation"
                );
                continue;
            }
        }

        // Also skip if a newer message from the same peer already exists in DB (handles sequential
        // burst processing as well as concurrent tasks).
        let latest_peer_msg_id = sqlx::query!(
            r#"
            SELECT id
            FROM messages
            WHERE chat_id = $1
              AND sender_id = $2
              AND deleted_at IS NULL
            ORDER BY created_at DESC, id DESC
            LIMIT 1
            "#,
            incoming.chat_id,
            incoming.sender_id
        )
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
        .map(|r| r.id);

        if let Some(latest_id) = latest_peer_msg_id {
            if latest_id != incoming.id {
                tracing::debug!(
                    chat_id = %incoming.chat_id,
                    message_id = %incoming.id,
                    %latest_id,
                    "skipping older burst message; latest peer message will trigger Digital Twin"
                );
                continue;
            }
        }

        // For AutoReply, respect offline grace delay and re-verify user hasn't come online or replied.
        if let TwinRoute::AutoReply { wait_before_send } = route {
            if !wait_before_send.is_zero() {
                tokio::time::sleep(wait_before_send).await;
            }
            if !is_latest_debounce_generation(incoming.chat_id, target_user_id, gen) {
                continue;
            }
            if state.ws.is_user_online(target_user_id).await {
                tracing::debug!(
                    chat_id = %incoming.chat_id,
                    user_id = %target_user_id,
                    "user came online during offline delay; cancelling AutoReply"
                );
                continue;
            }
            let last_human_sent_at = sqlx::query!(
                r#"
                SELECT MAX(created_at) AS last_sent_at
                FROM messages
                WHERE chat_id = $1
                  AND sender_id = $2
                  AND sent_by_twin = FALSE
                  AND deleted_at IS NULL
                "#,
                incoming.chat_id,
                target_user_id
            )
            .fetch_one(&state.db)
            .await
            .ok()
            .and_then(|r| r.last_sent_at);

            if is_user_recently_active(last_human_sent_at, Utc::now(), USER_ACTIVE_GUARD_SECS) {
                tracing::debug!(
                    chat_id = %incoming.chat_id,
                    user_id = %target_user_id,
                    "skipping Twin AutoReply because user sent a human message within the last 90s"
                );
                continue;
            }
        }

        // Acquire per-(chat_id, target_user_id) single-flight lock to prevent duplicate LLM calls or
        // duplicate AutoReply inserts when messages arrive in rapid bursts.
        let flight_lock = single_flight_lock(incoming.chat_id, target_user_id);
        let _flight_guard = flight_lock.lock().await;

        if !is_latest_debounce_generation(incoming.chat_id, target_user_id, gen) {
            tracing::debug!(
                chat_id = %incoming.chat_id,
                user_id = %target_user_id,
                "superseded while awaiting single-flight twin lock"
            );
            continue;
        }

        if matches!(route, TwinRoute::AutoReply { .. })
            && has_twin_replied_after_latest_peer(&state.db, incoming.chat_id, target_user_id).await
        {
            tracing::debug!(
                chat_id = %incoming.chat_id,
                user_id = %target_user_id,
                "skipping AutoReply: twin already replied after the latest peer message"
            );
            continue;
        }

        // === Build Three-Layer Context & Generate Decision ===
        let decision = match generate_twin_decision_for_user(
            state,
            incoming.chat_id,
            target_user_id,
            Some(incoming.sender_id),
            &candidate.persona_prompt,
            Some(text),
            None,
        )
        .await
        {
            Ok(d) => d,
            Err(AiError::Disabled) => return,
            Err(err) => {
                tracing::warn!(
                    chat_id = %incoming.chat_id,
                    user_id = %target_user_id,
                    error = %err,
                    "digital twin LLM generation failed"
                );
                continue;
            }
        };

        if !decision.should_reply || decision.reply.is_none() {
            if decision.needs_owner {
                let reason = decision.handoff_reason.unwrap_or_else(|| {
                    "Требуется ответ владельца: факт отсутствует в контексте.".to_owned()
                });
                state
                    .ws
                    .send_to_user(
                        target_user_id,
                        ServerEvent::TwinNeedsOwner {
                            chat_id: incoming.chat_id,
                            message_id: incoming.id,
                            reason,
                        },
                    )
                    .await;
            }
            continue;
        }

        let Some(reply_text) = decision.reply else {
            continue;
        };

        match route {
            TwinRoute::GhostText => {
                state
                    .ws
                    .send_to_user(
                        target_user_id,
                        ServerEvent::TwinDraftSuggested {
                            chat_id: incoming.chat_id,
                            suggested_text: reply_text,
                        },
                    )
                    .await;
            }
            TwinRoute::AutoReply { .. } => {
                // Re-verify user is still offline and didn't just send a message while LLM ran.
                if state.ws.is_user_online(target_user_id).await
                    || !is_latest_debounce_generation(incoming.chat_id, target_user_id, gen)
                {
                    continue;
                }

                let members = chats::chat_member_ids(&state.db, incoming.chat_id)
                    .await
                    .unwrap_or_default();
                let other_members: Vec<Uuid> = members
                    .iter()
                    .copied()
                    .filter(|id| *id != target_user_id)
                    .collect();

                // Natural typing cadence: emit TypingChanged(true), pause briefly, post message, emit TypingChanged(false).
                if !other_members.is_empty() {
                    state
                        .ws
                        .broadcast_to_users(
                            &other_members,
                            ServerEvent::TypingChanged {
                                chat_id: incoming.chat_id,
                                user_id: target_user_id,
                                is_typing: true,
                            },
                        )
                        .await;
                }

                let typing_ms = if state.ai.config.twin_debounce_ms < 200 {
                    20
                } else {
                    (350 + (reply_text.chars().count() as u64) * 15).min(1_500)
                };
                tokio::time::sleep(Duration::from_millis(typing_ms)).await;

                // Final pre-send guard: verify generation is still latest, user is still offline,
                // and no twin reply was already persisted after the latest peer message.
                let still_valid = !state.ws.is_user_online(target_user_id).await
                    && is_latest_debounce_generation(incoming.chat_id, target_user_id, gen)
                    && !has_twin_replied_after_latest_peer(
                        &state.db,
                        incoming.chat_id,
                        target_user_id,
                    )
                    .await;

                if still_valid {
                    if let Some(twin_msg) = insert_twin_message(
                        state,
                        incoming.chat_id,
                        target_user_id,
                        incoming.thread_id,
                        &reply_text,
                    )
                    .await
                    {
                        state
                            .ws
                            .broadcast_to_users(
                                &members,
                                ServerEvent::MessageReceived { message: twin_msg },
                            )
                            .await;
                    }
                }

                if !other_members.is_empty() {
                    state
                        .ws
                        .broadcast_to_users(
                            &other_members,
                            ServerEvent::TypingChanged {
                                chat_id: incoming.chat_id,
                                user_id: target_user_id,
                                is_typing: false,
                            },
                        )
                        .await;
                }
            }
            TwinRoute::Skip => {}
        }
    }
}

/// Runs the shared Three-Layer Memory, gender-aware, SQL-isolated Digital Twin suggestion
/// pipeline for `target_user_id` inside `chat_id`. Used by both background reactive routing
/// (`process_digital_twin`) and the on-demand `POST /api/v1/chats/{id}/twin/suggest` endpoint.
pub async fn generate_twin_decision_for_user(
    state: &AppState,
    chat_id: Uuid,
    target_user_id: Uuid,
    peer_user_id: Option<Uuid>,
    persona_prompt: &str,
    latest_incoming_text: Option<&str>,
    draft_prefix: Option<&str>,
) -> Result<TwinDecision, AiError> {
    // === LAYER 1: Owner Identity, Persona Rules, Public Facts, Style & Accepted Feedback ===
    let owner_profile = sqlx::query!(
        r#"
        SELECT
            COALESCE(display_name, first_name, username, phone) AS "name!",
            gender,
            bio
        FROM users
        WHERE id = $1
        "#,
        target_user_id
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();

    let owner_name = owner_profile
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Владелец".to_owned());
    let owner_gender = owner_profile
        .as_ref()
        .map(|p| UserGender::from_str_lossy(&p.gender))
        .unwrap_or(UserGender::Unspecified);
    let owner_bio = owner_profile
        .as_ref()
        .and_then(|p| p.bio.clone())
        .unwrap_or_default();

    let persona = sqlx::query!(
        r#"
        SELECT style_rules, public_facts
        FROM user_personas
        WHERE user_id = $1
        "#,
        target_user_id
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();

    // Compute purely numeric texting style statistics across all the owner's human messages
    // (zero raw text from other chats enters the prompt — preventing cross-chat secret leaks).
    let global_style_texts: Vec<String> = sqlx::query!(
        r#"
        SELECT COALESCE(text, transcript) AS content
        FROM messages
        WHERE sender_id = $1
          AND sent_by_twin = FALSE
          AND deleted_at IS NULL
          AND (text IS NOT NULL OR transcript IS NOT NULL)
        ORDER BY created_at DESC
        LIMIT $2
        "#,
        target_user_id,
        USER_STYLE_SAMPLE_LIMIT
    )
    .fetch_all(&state.db)
    .await
    .map(|rows| {
        rows.into_iter()
            .filter_map(|r| r.content)
            .filter(|s| !s.trim().is_empty())
            .collect()
    })
    .unwrap_or_default();
    let style_profile = analyze_user_style(&global_style_texts);

    // Strictly scope raw few-shot message examples to the CURRENT chat only so raw secrets or
    // private details from other chats can NEVER leak into this chat's prompt.
    let style_samples: Vec<String> = sqlx::query!(
        r#"
        SELECT COALESCE(text, transcript) AS content
        FROM messages
        WHERE chat_id = $1
          AND sender_id = $2
          AND sent_by_twin = FALSE
          AND deleted_at IS NULL
          AND (text IS NOT NULL OR transcript IS NOT NULL)
        ORDER BY created_at DESC
        LIMIT $3
        "#,
        chat_id,
        target_user_id,
        USER_STYLE_SAMPLE_LIMIT
    )
    .fetch_all(&state.db)
    .await
    .map(|rows| {
        rows.into_iter()
            .filter_map(|r| r.content)
            .filter(|s| !s.trim().is_empty())
            .collect()
    })
    .unwrap_or_default();

    // Scope accepted Ghost-Text examples to the current chat as well to prevent cross-chat leakage.
    let accepted_examples: Vec<String> = sqlx::query!(
        r#"
        SELECT suggested_text
        FROM twin_feedback
        WHERE user_id = $1
          AND chat_id = $2
          AND outcome = 'accepted'
        ORDER BY created_at DESC
        LIMIT $3
        "#,
        target_user_id,
        chat_id,
        ACCEPTED_FEEDBACK_LIMIT
    )
    .fetch_all(&state.db)
    .await
    .map(|rows| rows.into_iter().map(|r| r.suggested_text).collect())
    .unwrap_or_default();

    // === LAYER 2: Peer Identity & Relationship Context ===
    let peer_profile = match peer_user_id {
        Some(pid) => sqlx::query!(
            r#"
            SELECT
                COALESCE(display_name, first_name, username, phone) AS "name!",
                gender,
                bio
            FROM users
            WHERE id = $1
            "#,
            pid
        )
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten(),
        None => None,
    };

    let peer_name = peer_profile
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Собеседник".to_owned());
    let peer_gender = peer_profile
        .as_ref()
        .map(|p| UserGender::from_str_lossy(&p.gender))
        .unwrap_or(UserGender::Unspecified);
    let peer_bio = peer_profile
        .as_ref()
        .and_then(|p| p.bio.clone())
        .unwrap_or_default();

    let relationship = match peer_user_id {
        Some(pid) => sqlx::query!(
            r#"
            SELECT role_label, formality, tone_notes
            FROM relationship_contexts
            WHERE user_id = $1 AND peer_id = $2
            "#,
            target_user_id,
            pid
        )
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten(),
        None => None,
    };

    // === LAYER 3: Current Chat History + Current Chat Memories + SQL-Isolated Cross-Chat Shareable Memories ===
    let recent_chat_rows = sqlx::query!(
        r#"
        SELECT
            m.sender_id,
            m.text,
            m.transcript,
            COALESCE(u.display_name, u.first_name, u.username, u.phone) AS "sender_name!"
        FROM messages m
        INNER JOIN users u ON u.id = m.sender_id
        WHERE m.chat_id = $1
          AND m.deleted_at IS NULL
          AND (m.text IS NOT NULL OR m.transcript IS NOT NULL)
        ORDER BY m.created_at DESC
        LIMIT 12
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let recent_chat_lines: Vec<String> = recent_chat_rows
        .into_iter()
        .rev()
        .filter_map(|r| {
            let body = r.text.or(r.transcript)?;
            let trimmed = body.trim();
            if trimmed.is_empty() {
                return None;
            }
            let role = if r.sender_id == target_user_id {
                format!("ME ({owner_name})")
            } else {
                format!("PEER ({})", r.sender_name)
            };
            Some(format!("{role}: {trimmed}"))
        })
        .collect();

    let current_chat_memories: Vec<String> = sqlx::query!(
        r#"
        SELECT kind, content, due_at
        FROM chat_memories
        WHERE chat_id = $1
        ORDER BY created_at DESC
        LIMIT 12
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|r| match r.due_at {
                Some(dt) => format!("[{}] {} (due {})", r.kind, r.content, dt.to_rfc3339()),
                None => format!("[{}] {}", r.kind, r.content),
            })
            .collect()
    })
    .unwrap_or_default();

    // STRICT SQL PRIVACY ISOLATION: ONLY `visibility = 'shareable'` from other chats!
    let cross_chat_shareable: Vec<String> =
        fetch_cross_chat_shareable_memories(&state.db, target_user_id, chat_id)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|r| match r.due_at {
                Some(dt) => format!("[{}] {} (due {})", r.kind, r.content, dt.to_rfc3339()),
                None => format!("[{}] {}", r.kind, r.content),
            })
            .collect();

    let persona_style_rules = persona
        .as_ref()
        .map(|p| p.style_rules.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("(none yet)");
    let persona_public_facts = persona
        .as_ref()
        .map(|p| p.public_facts.to_string())
        .unwrap_or_else(|| "[]".to_owned());

    let relationship_block = match relationship {
        Some(rel) => format!(
            "role={}, formality={}, tone_notes={}",
            if rel.role_label.is_empty() {
                "unspecified"
            } else {
                &rel.role_label
            },
            rel.formality,
            if rel.tone_notes.is_empty() {
                "none"
            } else {
                &rel.tone_notes
            }
        ),
        None => "role=unspecified, formality=casual, tone_notes=none".to_owned(),
    };

    let gender_guidance = format_gender_guidance(owner_gender, peer_gender);
    let prefix_instruction = match draft_prefix.map(str::trim).filter(|s| !s.is_empty()) {
        Some(prefix) => format!(
            "\nOwner's partial draft prefix (continue seamlessly starting with this exact prefix):\n{prefix}\n"
        ),
        None => String::new(),
    };
    let latest_incoming_block = match latest_incoming_text.map(str::trim).filter(|s| !s.is_empty())
    {
        Some(incoming) => format!("Latest incoming message from {peer_name}:\n{incoming}"),
        None => format!("Generate a helpful next message or reply to {peer_name} based on the conversation above."),
    };

    let user_prompt = format!(
        "=== LAYER 1: OWNER IDENTITY & STYLE ===\n\
         Owner: {owner_name} (gender={}; bio={})\n\
         Owner custom persona instructions: {}\n\
         Learned style rules: {persona_style_rules}\n\
         Public facts: {persona_public_facts}\n\
         Computed texting style: {}\n\
         Recent messages by owner (for tone/style):\n{}\n\
         Previously accepted ghost-text drafts:\n{}\n\n\
         === LAYER 2: PEER & RELATIONSHIP ===\n\
         Peer: {peer_name} (gender={}; bio={})\n\
         Relationship context: {relationship_block}\n\
         Grammatical gender rules:\n{gender_guidance}\n\n\
         === LAYER 3: GROUNDED MEMORY & CONVERSATION ===\n\
         Current chat memories:\n{}\n\
         Shareable facts from owner's other chats:\n{}\n\
         Recent conversation in this chat:\n{}\n\n\
         {latest_incoming_block}\n{prefix_instruction}\n\
         Respond with strict JSON ONLY: {{\"should_reply\": bool, \"reply\": string|null, \"needs_owner\": bool, \"handoff_reason\": string|null}}",
        owner_gender.as_str(),
        if owner_bio.is_empty() { "none" } else { &owner_bio },
        if persona_prompt.is_empty() {
            "Reply naturally in the owner's tone."
        } else {
            persona_prompt
        },
        style_profile.format_summary(),
        if style_samples.is_empty() {
            "(none)".to_owned()
        } else {
            style_samples
                .iter()
                .map(|s| format!("- {s}"))
                .collect::<Vec<_>>()
                .join("\n")
        },
        if accepted_examples.is_empty() {
            "(none)".to_owned()
        } else {
            accepted_examples
                .iter()
                .map(|s| format!("- {s}"))
                .collect::<Vec<_>>()
                .join("\n")
        },
        peer_gender.as_str(),
        if peer_bio.is_empty() { "none" } else { &peer_bio },
        if current_chat_memories.is_empty() {
            "(none)".to_owned()
        } else {
            current_chat_memories.join("\n")
        },
        if cross_chat_shareable.is_empty() {
            "(none)".to_owned()
        } else {
            cross_chat_shareable.join("\n")
        },
        recent_chat_lines.join("\n"),
    );

    let llm_resp = state
        .ai
        .llm
        .complete_json(TWIN_SYSTEM_PROMPT, &user_prompt)
        .await?;

    let mut decision = parse_twin_decision(&llm_resp);
    if let (Some(prefix), Some(reply)) = (
        draft_prefix
            .map(str::trim_start)
            .filter(|s| !s.trim().is_empty()),
        decision.reply.as_mut(),
    ) {
        let prefix_trimmed = prefix.trim_end();
        let prefix_lower = prefix_trimmed.to_lowercase();
        let reply_lower = reply.to_lowercase();
        if !reply_lower.starts_with(&prefix_lower) {
            let needs_space = !prefix.ends_with(char::is_whitespace)
                && !reply.starts_with([',', '.', '!', '?', ':', ';', ')', ' ']);
            *reply = if needs_space {
                format!("{prefix_trimmed} {}", reply.trim_start())
            } else {
                format!("{prefix}{}", reply.trim_start())
            };
        }
    }
    Ok(decision)
}

async fn insert_twin_message(
    state: &AppState,
    chat_id: Uuid,
    twin_owner_id: Uuid,
    thread_id: Option<Uuid>,
    text: &str,
) -> Option<MessageDto> {
    let inserted = match sqlx::query!(
        r#"
        INSERT INTO messages (chat_id, sender_id, thread_id, kind, text, sent_by_twin, delivery_status)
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

/// Runs a single background style-reflection LLM call comparing the user's latest 10 `twin_feedback`
/// entries (accepted, edited, dismissed) against existing `user_personas.style_rules` and updates
/// `user_personas.style_rules`.
pub async fn run_style_reflection(state: &AppState, user_id: Uuid) {
    let rows = match sqlx::query!(
        r#"
        SELECT suggested_text, actual_text, outcome
        FROM twin_feedback
        WHERE user_id = $1
        ORDER BY created_at DESC
        LIMIT 10
        "#,
        user_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(%user_id, error = %err, "failed loading twin_feedback for style reflection");
            return;
        }
    };

    if rows.is_empty() {
        return;
    }

    let current_rules = sqlx::query!(
        r#"
        SELECT style_rules
        FROM user_personas
        WHERE user_id = $1
        "#,
        user_id
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten()
    .map(|r| r.style_rules)
    .unwrap_or_default();

    let payload = json!({
        "current_style_rules": current_rules,
        "recent_feedback": rows.into_iter().map(|r| json!({
            "outcome": r.outcome,
            "suggested_text": r.suggested_text,
            "actual_text": r.actual_text,
        })).collect::<Vec<_>>()
    });

    let user_prompt = format!(
        "Analyze the user's Ghost-Text feedback and update style_rules:\n{}",
        serde_json::to_string_pretty(&payload).unwrap_or_default()
    );

    let llm_resp = match state
        .ai
        .llm
        .complete_json(STYLE_REFLECTION_SYSTEM_PROMPT, &user_prompt)
        .await
    {
        Ok(v) => v,
        Err(AiError::Disabled) => return,
        Err(err) => {
            tracing::warn!(%user_id, error = %err, "style reflection LLM call failed");
            return;
        }
    };

    let Some(new_rules) = llm_resp
        .get("style_rules")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return;
    };

    let truncated: String = new_rules.chars().take(1_500).collect();

    if let Err(err) = sqlx::query!(
        r#"
        INSERT INTO user_personas (user_id, style_rules, updated_at)
        VALUES ($1, $2, NOW())
        ON CONFLICT (user_id)
        DO UPDATE SET
            style_rules = EXCLUDED.style_rules,
            updated_at = NOW()
        "#,
        user_id,
        truncated
    )
    .execute(&state.db)
    .await
    {
        tracing::warn!(%user_id, error = %err, "failed persisting reflected user_personas.style_rules");
    }
}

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
    fn presence_routing_supports_simultaneous_ghost_text_and_offline_auto_reply() {
        let now = Instant::now();

        // Both Ghost-Text and Offline AutoReply enabled simultaneously:
        // Online -> GhostText
        assert_eq!(
            resolve_presence_route(TwinMode::Suggest, true, true, true, None, now, 120),
            TwinRoute::GhostText
        );
        // Offline for 30s (out of 120s delay) -> AutoReply waiting remaining 90s
        let route_recent_offline = resolve_presence_route(
            TwinMode::Suggest,
            true,
            true,
            false,
            Some(now - Duration::from_secs(30)),
            now,
            120,
        );
        assert_eq!(
            route_recent_offline,
            TwinRoute::AutoReply {
                wait_before_send: Duration::from_secs(90)
            }
        );
        // Offline for 180s (> 120s delay) -> AutoReply immediately (Duration::ZERO)
        assert_eq!(
            resolve_presence_route(
                TwinMode::Suggest,
                true,
                true,
                false,
                Some(now - Duration::from_secs(180)),
                now,
                120
            ),
            TwinRoute::AutoReply {
                wait_before_send: Duration::ZERO
            }
        );
        // Ghost-Text only while offline -> Skip
        assert_eq!(
            resolve_presence_route(TwinMode::Suggest, true, false, false, None, now, 120),
            TwinRoute::Skip
        );
        // Everything off -> Skip
        assert_eq!(
            resolve_presence_route(TwinMode::Off, false, false, true, None, now, 120),
            TwinRoute::Skip
        );
    }

    #[test]
    fn parse_twin_decision_handles_reply_abstention_and_owner_handoff() {
        let yes = parse_twin_decision(&json!({
            "should_reply": true,
            "reply": "  I'll be there at 3pm!  ",
            "needs_owner": false,
            "handoff_reason": null
        }));
        assert!(yes.should_reply);
        assert_eq!(yes.reply.as_deref(), Some("I'll be there at 3pm!"));
        assert!(!yes.needs_owner);

        let abstain = parse_twin_decision(&json!({
            "should_reply": false,
            "reply": null,
            "needs_owner": true,
            "handoff_reason": "Название кафе не указано в истории"
        }));
        assert!(!abstain.should_reply);
        assert!(abstain.reply.is_none());
        assert!(abstain.needs_owner);
        assert_eq!(
            abstain.handoff_reason.as_deref(),
            Some("Название кафе не указано в истории")
        );

        let blank = parse_twin_decision(&json!({
            "should_reply": true,
            "reply": "   "
        }));
        assert!(!blank.should_reply);
        assert!(blank.reply.is_none());
    }

    #[test]
    fn gender_guidance_explicitly_covers_owner_and_peer_forms() {
        let guidance = format_gender_guidance(UserGender::Male, UserGender::Female);
        assert!(guidance.contains("Owner is MALE"));
        assert!(guidance.contains("я сделал"));
        assert!(guidance.contains("Peer is FEMALE"));
        assert!(guidance.contains("ты сделала"));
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
        assert!(TWIN_SYSTEM_PROMPT.contains("GRAMMATICAL GENDER ACCURACY"));
        assert!(TWIN_SYSTEM_PROMPT.contains("needs_owner"));
        assert!(TWIN_SYSTEM_PROMPT.contains("Я могу рассказать много нового"));
        assert!(TWIN_SYSTEM_PROMPT.contains("NEVER mix English"));
        assert!(TWIN_SYSTEM_PROMPT.contains("Как называется та кафешка?"));
    }
}
