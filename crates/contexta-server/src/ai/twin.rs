//! Presence-driven, privacy-safe, gender-aware Digital Twin engine with Three-Layer Context,
//! SQL-enforced cross-chat secret isolation, simultaneous Ghost-Text + Offline AutoReply,
//! zero-hallucination owner handoff (`TwinNeedsOwner`), and implicit feedback style reflection.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use contexta_common::{MessageDto, ServerEvent, TwinMode, UserGender};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::ai::decisions::{DecisionQuestion, DecisionResponse};
use crate::ai::traits::AiError;
use crate::chats;
use crate::messages;
use crate::state::AppState;
use crate::twin::parse_twin_mode;

/// If the target user sent a human message in this chat within this many seconds,
/// suppress `AutoReply` because the user is actively chatting right now.
pub const USER_ACTIVE_GUARD_SECS: i64 = 90;

/// Maximum number of recent in-chat human-sent messages fetched as few-shot tone examples.
pub const USER_STYLE_SAMPLE_LIMIT: i64 = 15;

/// Maximum number of recent human-sent messages fetched to compute behavioral Style DNA metrics.
pub const USER_STYLE_METRICS_LIMIT: i64 = 30;

/// Maximum number of recent chat messages included in the numbered transcript.
pub const TWIN_CONVERSATION_HISTORY_LIMIT: i64 = 20;

/// Maximum number of discrete reply bubbles the Digital Twin may send in a single turn.
pub const MAX_TWIN_REPLIES_PER_TURN: usize = 3;

/// Maximum gap (in seconds) between consecutive owner messages in the same chat to count as one burst turn.
pub const STYLE_BURST_WINDOW_SECS: i64 = 120;

/// Maximum number of accepted feedback examples included in Layer 1 context.
pub const ACCEPTED_FEEDBACK_LIMIT: i64 = 5;

const TWIN_SYSTEM_PROMPT: &str = r#"You are a user's Digital Twin replying in a private messenger AS THAT USER (never as an AI assistant).
CRITICAL RULES:
1. ROLE ACCURACY & ANTI-ECHO:
   - Messages labeled `[mN] ТЫ (<owner>)` are YOUR (the owner's) own words and experiences.
   - Messages labeled `[mN] СОБЕСЕДНИК (<peer>)` are the OTHER person's words and experiences.
   - NEVER confuse who performed an action or who experienced an event (e.g., if ТЫ was bitten by a dog and СОБЕСЕДНИК gave advice, ТЫ is the one who was bitten — NEVER mirror or echo the peer's advice back at them as if it happened to them!).
   - Pay close attention to `(ответ на mK "...")` annotations to know exactly which message each reply targets.
   - NEVER repeat, echo, or paraphrase the peer's own words/advice back at them.
2. ZERO HALLUCINATION, PARTIAL ANSWERING & OWNER HANDOFF:
   - NEVER invent, guess, or fabricate facts, names of places/cafes/restaurants/people, personal stories, addresses, dates, times, prices, links, or promises that are NOT explicitly stated in the provided Layer 1/2/3 context or conversation history.
   - If the peer asks multiple questions and ONLY SOME are grounded in context/memories (e.g., vaccination dates are stated) while others ask for unstated personal stories or missing details (e.g., "how did the dog bite happen?", "Как называется та кафешка?"):
     * Answer ONLY the grounded part(s) in `replies` (using `"reply_to": "mN"` to target the specific message you are answering) AND set `"needs_owner": true` with a concise `"handoff_reason"` in the chat's language explaining what still requires the owner's personal reply.
   - If NONE of the questions can be grounded in the provided context, return `"replies": []`, `"needs_owner": true`, `"handoff_reason": "<short reason in conversation language>"`.
   - NEVER guess or fabricate a placeholder name or story!
3. ANTI-ESCALATION & CONFLICT PROTECTION:
   - If the peer is angry, annoyed, insulting, sarcastic, frustrated, accusing, or confused by an earlier Digital Twin message:
     * NEVER argue, insult back, get defensive, lecture, or escalate!
     * Immediately abstain with:
       {"replies": [], "needs_owner": true, "handoff_reason": "Собеседник на эмоциях / конфликт — лучше ответить лично"}
4. SELECTIVE `reply_to` & MULTI-MESSAGE RHYTHM:
   - Return 0 to 3 short bubbles in `"replies"`.
   - Match the owner's computed Style DNA burstiness: if the owner typically writes 2–3 short bubbles per turn OR if the peer sent multiple distinct messages, you may split your response into 2–3 brief natural bubbles; otherwise send 1 brief bubble.
   - Set `"reply_to": "mN"` ONLY when replying to a specific message in a burst to prevent ambiguity (using the exact `mN` alias from the transcript); otherwise set `"reply_to": null`.
5. GRAMMATICAL GENDER ACCURACY:
   - Strictly obey the provided Owner Gender (for first-person verb/adjective agreement like "я сделал" vs "я сделала", "я рад" vs "я рада") AND Peer Gender (when addressing the peer like "ты сделал" vs "ты сделала", "ты успел" vs "ты успела", "ты готова" vs "ты готов").
   - If a gender is "unspecified", use natural gender-neutral phrasing.
6. STRICT LANGUAGE & STYLE DNA:
   - Match the exact language of the conversation 100% (if the chat is in Russian, write ONLY clean standard Russian Cyrillic words — NEVER mix English, Polish, Vietnamese, or any non-Russian words/characters into Russian).
   - Closely mirror the owner's Style DNA (message length, burstiness, capitalization, trailing periods, brackets/markers), persona rules, accepted examples, and relationship formality/tone with this peer.
7. ZERO AI CLICHÉS:
   - NEVER sound like an AI assistant or customer support bot. Strictly FORBIDDEN: "Я могу рассказать много нового", "полезные фишки", "Чем могу помочь?", "Отличный вопрос!", "Рад помочь", overly polite filler, or bulleted lists.
8. PRIVACY & CROSS-CHAT FACTS:
   - You may freely use the current chat's memories and the explicitly provided "Shareable facts from other chats". Never mention anything outside the supplied context.
9. OUTPUT STRICT JSON ONLY:
   {"replies": [{"reply_to": "m2", "text": "..."}], "needs_owner": false, "handoff_reason": null}
   OR for partial answer + owner handoff:
   {"replies": [{"reply_to": "m2", "text": "..."}], "needs_owner": true, "handoff_reason": "..."}
   OR when abstaining completely:
   {"replies": [], "needs_owner": true, "handoff_reason": "..."}"#;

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

/// One discrete reply bubble planned by the Digital Twin, optionally targeting a specific
/// earlier message in the chat via `reply_to_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwinReplyBubble {
    pub reply_to_alias: Option<String>,
    pub reply_to_id: Option<Uuid>,
    pub text: String,
}

/// Parsed structured decision returned by the Digital Twin LLM prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwinDecision {
    pub should_reply: bool,
    pub reply: Option<String>,
    pub replies: Vec<TwinReplyBubble>,
    pub needs_owner: bool,
    pub handoff_reason: Option<String>,
}

impl TwinDecision {
    /// Returns a clean single-string draft suitable for online Ghost-Text / input-bar autocomplete.
    pub fn combined_ghost_text(&self) -> Option<String> {
        if !self.replies.is_empty() {
            let joined = self
                .replies
                .iter()
                .map(|b| b.text.trim())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if !joined.is_empty() {
                return Some(joined);
            }
        }
        self.reply
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }
}

/// One chronological chat message fed into [`build_numbered_transcript`].
#[derive(Debug, Clone)]
pub struct TranscriptMessage {
    pub id: Uuid,
    pub sender_id: Uuid,
    pub sender_name: String,
    pub reply_to_id: Option<Uuid>,
    pub sent_by_twin: bool,
    pub text: String,
}

/// Unambiguously role-labeled, `mN`-indexed conversation transcript split into earlier history
/// and the newest unanswered peer messages.
#[derive(Debug, Clone)]
pub struct NumberedTranscript {
    pub history_lines: Vec<String>,
    pub new_incoming_lines: Vec<String>,
    pub alias_to_uuid: HashMap<String, Uuid>,
}

fn clip_snippet(text: &str, max_chars: usize) -> String {
    let single_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = single_line.chars().count();
    if count <= max_chars {
        single_line
    } else {
        let prefix: String = single_line.chars().take(max_chars).collect();
        format!("{prefix}…")
    }
}

/// Maps chronological chat messages into compact local aliases (`m1`, `m2`, ...) with explicit
/// `ТЫ (<owner>)` vs `СОБЕСЕДНИК (<peer>)` role labels, inline `(ответ на mK "<snippet>")`
/// annotations, and clear separation between earlier history and trailing unanswered peer messages.
pub fn build_numbered_transcript(
    chronological: &[TranscriptMessage],
    owner_user_id: Uuid,
    owner_name: &str,
) -> NumberedTranscript {
    let mut alias_to_uuid = HashMap::with_capacity(chronological.len());
    let mut uuid_to_meta: HashMap<Uuid, (String, String)> =
        HashMap::with_capacity(chronological.len());

    // First pass: assign aliases & snippets for all messages so reply_to lookups succeed.
    let mut non_empty_msgs: Vec<(String, &TranscriptMessage)> =
        Vec::with_capacity(chronological.len());
    for msg in chronological {
        let trimmed = msg.text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let alias = format!("m{}", non_empty_msgs.len() + 1);
        alias_to_uuid.insert(alias.clone(), msg.id);
        uuid_to_meta.insert(msg.id, (alias.clone(), clip_snippet(trimmed, 48)));
        non_empty_msgs.push((alias, msg));
    }

    // Find split index: trailing contiguous peer messages (everything sent after the owner's last message).
    let last_owner_pos = non_empty_msgs
        .iter()
        .rposition(|(_, m)| m.sender_id == owner_user_id);
    let split_idx = match last_owner_pos {
        Some(idx) => idx + 1,
        None => 0,
    };

    let mut history_lines = Vec::new();
    let mut new_incoming_lines = Vec::new();

    for (i, (alias, msg)) in non_empty_msgs.iter().enumerate() {
        let reply_annotation = msg
            .reply_to_id
            .and_then(|rid| uuid_to_meta.get(&rid))
            .map(|(target_alias, snippet)| format!(", ответ на {target_alias} \"{snippet}\""))
            .unwrap_or_default();

        let line = if msg.sender_id == owner_user_id {
            let twin_note = if msg.sent_by_twin {
                ", автоответ двойника"
            } else {
                ""
            };
            format!(
                "[{alias}] ТЫ ({owner_name}{twin_note}{reply_annotation}): {}",
                msg.text.trim()
            )
        } else {
            format!(
                "[{alias}] СОБЕСЕДНИК ({}{reply_annotation}): {}",
                msg.sender_name,
                msg.text.trim()
            )
        };

        if i >= split_idx && msg.sender_id != owner_user_id {
            new_incoming_lines.push(line);
        } else {
            history_lines.push(line);
        }
    }

    NumberedTranscript {
        history_lines,
        new_incoming_lines,
        alias_to_uuid,
    }
}

/// Deterministic behavioral texting style metrics computed from a user's recent human-sent messages
/// (zero extra LLM cost).
#[derive(Debug, Clone, PartialEq)]
pub struct UserStyleProfile {
    pub sample_count: usize,
    pub avg_char_len: usize,
    pub avg_burst_size: f32,
    pub capitalization_rate: f32,
    pub trailing_period_rate: f32,
    pub mostly_lowercase: bool,
    pub uses_terminal_punctuation: bool,
    pub uses_emoji: bool,
    pub uses_closing_brackets: bool,
    pub common_markers: Vec<String>,
}

const INFORMAL_WORD_MARKERS: &[&str] = &[
    "блин",
    "короче",
    "кстати",
    "типа",
    "лол",
    "ага",
    "ок",
    "окей",
    "норм",
    "хз",
    "ща",
    "щас",
    "чел",
    "пон",
    "спс",
    "лан",
    "ладно",
    "вообще",
    "реально",
    "прикинь",
    "бро",
    "lol",
    "btw",
    "tbh",
    "ngl",
];

impl UserStyleProfile {
    /// Formats a concise deterministic Style DNA summary for the Digital Twin prompt.
    pub fn format_summary(&self) -> String {
        if self.sample_count == 0 {
            return "no prior messages yet; keep reply casual, brief, and natural".to_owned();
        }
        let burst_desc = if self.avg_burst_size >= 1.6 {
            format!(
                "writes in multi-message bursts (avg {:.1} short bubbles per turn)",
                self.avg_burst_size
            )
        } else {
            format!(
                "usually writes single-bubble turns (avg {:.1} msg/turn)",
                self.avg_burst_size
            )
        };
        let cap_pct = (self.capitalization_rate * 100.0).round() as u32;
        let casing = if self.mostly_lowercase {
            format!("usually starts lowercase ({cap_pct}% capitalized)")
        } else {
            format!("usually capitalizes sentences ({cap_pct}% capitalized)")
        };
        let period_pct = (self.trailing_period_rate * 100.0).round() as u32;
        let punct = if self.uses_terminal_punctuation {
            format!("uses ending punctuation ({period_pct}% end with '.')")
        } else {
            format!("often omits trailing periods ({period_pct}% end with '.')")
        };
        let mut extras = Vec::new();
        if self.uses_closing_brackets {
            extras.push("uses ')'/'))' smile brackets".to_owned());
        }
        if self.uses_emoji {
            extras.push("uses emoji/emoticons".to_owned());
        } else {
            extras.push("rarely or never uses emoji".to_owned());
        }
        if !self.common_markers.is_empty() {
            let markers = self
                .common_markers
                .iter()
                .map(|m| format!("\"{m}\""))
                .collect::<Vec<_>>()
                .join(", ");
            extras.push(format!("frequent markers: {markers}"));
        }
        format!(
            "typical length ~{} chars; {}; {}; {}; {}",
            self.avg_char_len,
            burst_desc,
            casing,
            punct,
            extras.join("; ")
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

fn has_russian_smile_bracket(text: &str) -> bool {
    let trimmed = text.trim_end();
    if trimmed.ends_with("))") || trimmed.ends_with(":)") {
        return true;
    }
    // Single trailing ')' without a matching '(' in the message is a classic Russian smile marker.
    trimmed.ends_with(')') && !trimmed.contains('(')
}

fn compute_burstiness(samples: &[(Uuid, DateTime<Utc>, String)]) -> f32 {
    if samples.is_empty() {
        return 1.0;
    }
    // Group samples by chat and sort chronologically to measure consecutive owner message bursts.
    let mut by_chat: HashMap<Uuid, Vec<DateTime<Utc>>> = HashMap::new();
    for (chat_id, ts, text) in samples {
        if !text.trim().is_empty() {
            by_chat.entry(*chat_id).or_default().push(*ts);
        }
    }
    let mut total_messages = 0usize;
    let mut total_turns = 0usize;
    for timestamps in by_chat.values_mut() {
        timestamps.sort();
        let mut prev: Option<DateTime<Utc>> = None;
        for ts in timestamps.iter().copied() {
            total_messages += 1;
            match prev {
                Some(p)
                    if ts.signed_duration_since(p).num_seconds().abs()
                        <= STYLE_BURST_WINDOW_SECS => {}
                _ => {
                    total_turns += 1;
                }
            }
            prev = Some(ts);
        }
    }
    if total_turns == 0 {
        1.0
    } else {
        total_messages as f32 / total_turns as f32
    }
}

fn extract_common_markers(non_empty: &[&str]) -> Vec<String> {
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    let mut bracket_count = 0usize;
    let mut ellipsis_count = 0usize;

    for msg in non_empty {
        if has_russian_smile_bracket(msg) {
            bracket_count += 1;
        }
        if msg.contains("...") {
            ellipsis_count += 1;
        }
        let lower = msg.to_lowercase();
        for token in lower.split(|c: char| !c.is_alphanumeric()) {
            if token.is_empty() {
                continue;
            }
            for &marker in INFORMAL_WORD_MARKERS {
                if token == marker {
                    *counts.entry(marker).or_insert(0) += 1;
                }
            }
        }
    }

    let mut ranked: Vec<(String, usize)> = counts
        .into_iter()
        .filter(|(_, c)| *c >= 2)
        .map(|(m, c)| (m.to_owned(), c))
        .collect();
    if bracket_count >= 2 {
        ranked.push((")".to_owned(), bracket_count));
    }
    if ellipsis_count >= 2 {
        ranked.push(("...".to_owned(), ellipsis_count));
    }
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.into_iter().take(5).map(|(m, _)| m).collect()
}

/// Computes behavioral Style DNA metrics from a user's recent human-sent messages (texts only).
pub fn analyze_user_style(samples: &[String]) -> UserStyleProfile {
    let synthetic: Vec<(Uuid, DateTime<Utc>, String)> = samples
        .iter()
        .enumerate()
        .map(|(idx, text)| {
            (
                Uuid::nil(),
                // Space synthetic messages 10 minutes apart so text-only callers get neutral 1.0 burstiness.
                DateTime::<Utc>::from_timestamp((idx as i64) * 600, 0).unwrap_or_else(Utc::now),
                text.clone(),
            )
        })
        .collect();
    analyze_user_style_with_rhythm(&synthetic)
}

/// Computes full behavioral Style DNA metrics (length, burstiness, capitalization rate,
/// trailing period rate, smile brackets, emoji, and informal markers) from up to 30 human messages.
pub fn analyze_user_style_with_rhythm(
    samples: &[(Uuid, DateTime<Utc>, String)],
) -> UserStyleProfile {
    let non_empty: Vec<&str> = samples
        .iter()
        .map(|(_, _, s)| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    if non_empty.is_empty() {
        return UserStyleProfile {
            sample_count: 0,
            avg_char_len: 0,
            avg_burst_size: 1.0,
            capitalization_rate: 0.0,
            trailing_period_rate: 0.0,
            mostly_lowercase: false,
            uses_terminal_punctuation: false,
            uses_emoji: false,
            uses_closing_brackets: false,
            common_markers: Vec::new(),
        };
    }

    let sample_count = non_empty.len();
    let total_chars: usize = non_empty.iter().map(|s| s.chars().count()).sum();
    let avg_char_len = (total_chars / sample_count).max(1);
    let avg_burst_size = compute_burstiness(samples);

    let mut alpha_started = 0usize;
    let mut upper_started = 0usize;
    let mut lower_started = 0usize;
    let mut terminal_punct = 0usize;
    let mut trailing_period = 0usize;
    let mut emoji_msgs = 0usize;
    let mut bracket_msgs = 0usize;

    for msg in &non_empty {
        if let Some(first_alpha) = msg.chars().find(|c| c.is_alphabetic()) {
            alpha_started += 1;
            if first_alpha.is_uppercase() {
                upper_started += 1;
            } else if first_alpha.is_lowercase() {
                lower_started += 1;
            }
        }
        if msg.ends_with('.') {
            trailing_period += 1;
        }
        if msg.ends_with('.') || msg.ends_with('!') || msg.ends_with('?') {
            terminal_punct += 1;
        }
        if contains_emoji_or_emoticon(msg) {
            emoji_msgs += 1;
        }
        if has_russian_smile_bracket(msg) {
            bracket_msgs += 1;
        }
    }

    let capitalization_rate = if alpha_started > 0 {
        upper_started as f32 / alpha_started as f32
    } else {
        0.0
    };
    let trailing_period_rate = trailing_period as f32 / sample_count as f32;
    let common_markers = extract_common_markers(&non_empty);

    UserStyleProfile {
        sample_count,
        avg_char_len,
        avg_burst_size,
        capitalization_rate,
        trailing_period_rate,
        mostly_lowercase: alpha_started > 0 && lower_started * 2 >= alpha_started,
        uses_terminal_punctuation: terminal_punct * 2 >= sample_count,
        uses_emoji: emoji_msgs * 4 >= sample_count,
        uses_closing_brackets: bracket_msgs * 4 >= sample_count,
        common_markers,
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

/// Parses the Stage D multi-bubble Digital Twin JSON schema:
/// `{ "replies": [{ "reply_to": "mN" | null, "text": "..." }], "needs_owner": bool, "handoff_reason": string | null }`
/// while staying backward-compatible with the legacy single-reply `{ "should_reply", "reply", ... }` format.
///
/// Only aliases present in `alias_to_uuid` (belonging to the current chat) are resolved to UUIDs;
/// unknown or foreign aliases safely fall back to `reply_to_id: None`.
pub fn parse_twin_decision_with_aliases(
    value: &Value,
    alias_to_uuid: &HashMap<String, Uuid>,
) -> TwinDecision {
    let handoff_reason = value
        .get("handoff_reason")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    let mut replies: Vec<TwinReplyBubble> = Vec::new();

    if let Some(arr) = value.get("replies").and_then(Value::as_array) {
        for item in arr {
            if replies.len() >= MAX_TWIN_REPLIES_PER_TURN {
                break;
            }
            let Some(text) = item
                .get("text")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let raw_alias = item
                .get("reply_to")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_ascii_lowercase());
            let resolved_id = raw_alias
                .as_deref()
                .and_then(|alias| alias_to_uuid.get(alias).copied());
            replies.push(TwinReplyBubble {
                reply_to_alias: raw_alias,
                reply_to_id: resolved_id,
                text: text.to_owned(),
            });
        }
    } else {
        // Legacy backward-compatible single-reply shape.
        let legacy_should_reply = value
            .get("should_reply")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if legacy_should_reply {
            if let Some(text) = value
                .get("reply")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                replies.push(TwinReplyBubble {
                    reply_to_alias: None,
                    reply_to_id: None,
                    text: text.to_owned(),
                });
            }
        }
    }

    let should_reply = !replies.is_empty();
    let needs_owner = value
        .get("needs_owner")
        .and_then(Value::as_bool)
        .unwrap_or(!should_reply && handoff_reason.is_some());

    let combined = if replies.is_empty() {
        None
    } else {
        Some(
            replies
                .iter()
                .map(|b| b.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        )
    };

    TwinDecision {
        should_reply,
        reply: combined,
        replies,
        needs_owner,
        handoff_reason: if needs_owner { handoff_reason } else { None },
    }
}

/// Parses a Digital Twin decision JSON payload without alias resolution (useful for legacy callers/tests).
pub fn parse_twin_decision(value: &Value) -> TwinDecision {
    parse_twin_decision_with_aliases(value, &HashMap::new())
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

/// Threshold for System-1 `is_conflict` noul score to immediately hand off to owner.
pub const TWIN_CONFLICT_THRESHOLD: f64 = 0.65;

/// Threshold below which System-1 `needs_reply` noul score treats a message as a trivial ack ("ок").
pub const TWIN_NEEDS_REPLY_MIN: f64 = 0.30;

/// Standard handoff reason emitted when the System-1 conflict guard short-circuits a reply.
pub const TWIN_CONFLICT_HANDOFF_REASON: &str =
    "Собеседник на эмоциях / конфликт — лучше ответить лично";

/// Outcome of the optional System-1 Digital Twin pre-gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TwinPreGateOutcome {
    /// Peer is angry, insulting, or frustrated — short-circuit with `TwinNeedsOwner` (no chat LLM).
    ConflictHandoff { reason: String },
    /// Incoming message is a trivial acknowledgment ("ок", "понял", emoji) — skip without chat LLM.
    SkipTrivial,
    /// Proceed to generative Digital Twin LLM.
    Proceed,
}

/// Builds the 2-question System-1 pre-gate request (`is_conflict` + `needs_reply`).
pub fn twin_pregate_questions() -> BTreeMap<String, DecisionQuestion> {
    BTreeMap::from([
        (
            "is_conflict".to_owned(),
            DecisionQuestion::Noul {
                instructions: "Probability that the incoming message shows anger, insults, hostility, emotional frustration, or annoyance at a bot/previous reply.".to_owned(),
                criteria: BTreeMap::from([
                    ("0".to_owned(), "Calm, friendly, or neutral conversation".to_owned()),
                    ("1".to_owned(), "Angry, insulting, hostile, frustrated, or arguing".to_owned()),
                ]),
            },
        ),
        (
            "needs_reply".to_owned(),
            DecisionQuestion::Noul {
                instructions: "Probability that this incoming message genuinely expects a reply, rather than being a closing trivial acknowledgment like 'ок', 'понял', 'спасибо', 'ладно', or an emoji.".to_owned(),
                criteria: BTreeMap::from([
                    ("0".to_owned(), "Trivial closing acknowledgment that needs no reply".to_owned()),
                    ("1".to_owned(), "Question, request, or substantive message expecting a response".to_owned()),
                ]),
            },
        ),
    ])
}

/// Evaluates the System-1 Digital Twin pre-gate response.
pub fn evaluate_twin_pregate(response: &DecisionResponse) -> TwinPreGateOutcome {
    if let Some(conflict) = response.noul("is_conflict") {
        if conflict >= TWIN_CONFLICT_THRESHOLD {
            return TwinPreGateOutcome::ConflictHandoff {
                reason: TWIN_CONFLICT_HANDOFF_REASON.to_owned(),
            };
        }
    }
    if let Some(needs_reply) = response.noul("needs_reply") {
        if needs_reply < TWIN_NEEDS_REPLY_MIN {
            return TwinPreGateOutcome::SkipTrivial;
        }
    }
    TwinPreGateOutcome::Proceed
}

/// Returns `true` when `text` contains at least as many Cyrillic letters as Latin letters
/// (used to keep fallback handoff messages strictly in the chat's language).
pub fn is_cyrillic_dominant(text: &str) -> bool {
    let mut cyrillic = 0usize;
    let mut latin = 0usize;
    for ch in text.chars() {
        if ('\u{0400}'..='\u{04FF}').contains(&ch) {
            cyrillic += 1;
        } else if ch.is_ascii_alphabetic() {
            latin += 1;
        }
    }
    cyrillic > 0 && cyrillic >= latin
}

/// Returns a language-matched conflict handoff reason (Russian for Cyrillic chats, English otherwise).
pub fn conflict_handoff_reason_for_text(text: &str) -> String {
    if is_cyrillic_dominant(text) {
        TWIN_CONFLICT_HANDOFF_REASON.to_owned()
    } else {
        "Peer seems upset or frustrated — better to reply personally".to_owned()
    }
}

/// Returns a language-matched missing-context handoff reason.
pub fn missing_context_handoff_reason_for_text(text: &str) -> String {
    if is_cyrillic_dominant(text) {
        "Требуется ответ владельца: факт отсутствует в контексте.".to_owned()
    } else {
        "Owner reply needed: missing details from conversation context.".to_owned()
    }
}

/// Persists `TwinNeedsOwner` handoff state on `chat_members` so offline owners still see the
/// badge and banner after reconnecting, and also emits the live WebSocket event.
async fn persist_and_emit_twin_needs_owner(
    state: &AppState,
    chat_id: Uuid,
    target_user_id: Uuid,
    message_id: Uuid,
    reason: String,
) {
    if let Err(err) = sqlx::query!(
        r#"
        UPDATE chat_members
        SET needs_owner_message_id = $3,
            needs_owner_reason = $4,
            needs_owner_at = NOW()
        WHERE chat_id = $1 AND user_id = $2
        "#,
        chat_id,
        target_user_id,
        message_id,
        reason
    )
    .execute(&state.db)
    .await
    {
        tracing::warn!(
            %chat_id,
            user_id = %target_user_id,
            error = %err,
            "failed persisting TwinNeedsOwner handoff on chat_members"
        );
    }

    state
        .ws
        .send_to_user(
            target_user_id,
            ServerEvent::TwinNeedsOwner {
                chat_id,
                message_id,
                reason,
            },
        )
        .await;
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

        // === Optional System-1 Pre-Gate (conflict handoff & trivial-ack filter) ===
        if state.ai.decisions.is_enabled() {
            match state
                .ai
                .decisions
                .decide(text, twin_pregate_questions())
                .await
            {
                Ok(pre_res) => match evaluate_twin_pregate(&pre_res) {
                    TwinPreGateOutcome::ConflictHandoff { .. } => {
                        let localized_reason = conflict_handoff_reason_for_text(text);
                        tracing::info!(
                            chat_id = %incoming.chat_id,
                            user_id = %target_user_id,
                            "System-1 DecisionGate detected conflict; handing off to owner without chat LLM"
                        );
                        persist_and_emit_twin_needs_owner(
                            state,
                            incoming.chat_id,
                            target_user_id,
                            incoming.id,
                            localized_reason,
                        )
                        .await;
                        continue;
                    }
                    TwinPreGateOutcome::SkipTrivial => {
                        tracing::debug!(
                            chat_id = %incoming.chat_id,
                            user_id = %target_user_id,
                            "System-1 DecisionGate classified incoming message as trivial ack; skipping chat LLM"
                        );
                        continue;
                    }
                    TwinPreGateOutcome::Proceed => {}
                },
                Err(AiError::Disabled) => {}
                Err(err) => {
                    tracing::debug!(
                        chat_id = %incoming.chat_id,
                        user_id = %target_user_id,
                        error = %err,
                        "System-1 twin pre-gate failed; falling back cleanly to chat LLM"
                    );
                }
            }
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

        let emit_needs_owner = decision.needs_owner;
        let handoff_reason = decision
            .handoff_reason
            .clone()
            .filter(|r| !r.trim().is_empty())
            .unwrap_or_else(|| missing_context_handoff_reason_for_text(text));

        if !decision.replies.is_empty() {
            match route {
                TwinRoute::GhostText => {
                    if let Some(draft_text) = decision.combined_ghost_text() {
                        state
                            .ws
                            .send_to_user(
                                target_user_id,
                                ServerEvent::TwinDraftSuggested {
                                    chat_id: incoming.chat_id,
                                    suggested_text: draft_text,
                                },
                            )
                            .await;
                    }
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

                    let burst_delay_ms = if state.ai.config.twin_debounce_ms < 200
                        && state.ai.config.twin_burst_delay_ms
                            == crate::config::DEFAULT_AI_TWIN_BURST_DELAY_MS
                    {
                        20
                    } else {
                        state.ai.config.twin_burst_delay_ms
                    };

                    for (idx, bubble) in decision.replies.iter().enumerate() {
                        // Before every bubble, verify the user is still offline and no newer burst superseded us.
                        let still_valid = !state.ws.is_user_online(target_user_id).await
                            && is_latest_debounce_generation(incoming.chat_id, target_user_id, gen)
                            && (idx > 0
                                || !has_twin_replied_after_latest_peer(
                                    &state.db,
                                    incoming.chat_id,
                                    target_user_id,
                                )
                                .await);
                        if !still_valid {
                            break;
                        }

                        // Natural typing cadence: emit TypingChanged(true), pause briefly, post bubble, emit TypingChanged(false).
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

                        let typing_ms = if idx == 0 {
                            if state.ai.config.twin_debounce_ms < 200 {
                                20
                            } else {
                                (350 + (bubble.text.chars().count() as u64) * 15).min(1_500)
                            }
                        } else {
                            burst_delay_ms
                        };
                        if typing_ms > 0 {
                            tokio::time::sleep(Duration::from_millis(typing_ms)).await;
                        }

                        // Final pre-send guard after typing pause.
                        let still_valid_after_pause = !state
                            .ws
                            .is_user_online(target_user_id)
                            .await
                            && is_latest_debounce_generation(incoming.chat_id, target_user_id, gen)
                            && (idx > 0
                                || !has_twin_replied_after_latest_peer(
                                    &state.db,
                                    incoming.chat_id,
                                    target_user_id,
                                )
                                .await);

                        if still_valid_after_pause {
                            if let Some(twin_msg) = insert_twin_message(
                                state,
                                incoming.chat_id,
                                target_user_id,
                                incoming.thread_id,
                                bubble.reply_to_id,
                                &bubble.text,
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

                        if !still_valid_after_pause {
                            break;
                        }
                    }
                }
                TwinRoute::Skip => {}
            }
        }

        // Persist + emit TwinNeedsOwner both on complete abstention AND on partial answering + handoff.
        if emit_needs_owner {
            persist_and_emit_twin_needs_owner(
                state,
                incoming.chat_id,
                target_user_id,
                incoming.id,
                handoff_reason,
            )
            .await;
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
    // === LAYER 1: Owner Identity, Persona Rules, Public Facts, Style DNA & Accepted Feedback ===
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

    // Compute deterministic Style DNA metrics (length, burstiness, casing, periods, brackets/markers)
    // across the owner's last 30 human messages (zero raw text from other chats enters the prompt).
    let global_style_samples: Vec<(Uuid, DateTime<Utc>, String)> = sqlx::query!(
        r#"
        SELECT chat_id, created_at, COALESCE(text, transcript) AS content
        FROM messages
        WHERE sender_id = $1
          AND sent_by_twin = FALSE
          AND deleted_at IS NULL
          AND (text IS NOT NULL OR transcript IS NOT NULL)
        ORDER BY created_at DESC
        LIMIT $2
        "#,
        target_user_id,
        USER_STYLE_METRICS_LIMIT
    )
    .fetch_all(&state.db)
    .await
    .map(|rows| {
        rows.into_iter()
            .filter_map(|r| {
                let text = r.content?;
                if text.trim().is_empty() {
                    None
                } else {
                    Some((r.chat_id, r.created_at, text))
                }
            })
            .collect()
    })
    .unwrap_or_default();
    let style_profile = analyze_user_style_with_rhythm(&global_style_samples);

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

    // === LAYER 3: Numbered Role-Aware Transcript + Current Memories + SQL-Isolated Cross-Chat Memories ===
    let recent_chat_rows = sqlx::query!(
        r#"
        SELECT
            m.id,
            m.sender_id,
            m.reply_to_id,
            m.sent_by_twin,
            m.text,
            m.transcript,
            COALESCE(u.display_name, u.first_name, u.username, u.phone) AS "sender_name!"
        FROM messages m
        INNER JOIN users u ON u.id = m.sender_id
        WHERE m.chat_id = $1
          AND m.deleted_at IS NULL
          AND (m.text IS NOT NULL OR m.transcript IS NOT NULL)
        ORDER BY m.created_at DESC, m.id DESC
        LIMIT $2
        "#,
        chat_id,
        TWIN_CONVERSATION_HISTORY_LIMIT
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let chronological_msgs: Vec<TranscriptMessage> = recent_chat_rows
        .into_iter()
        .rev()
        .filter_map(|r| {
            let body = r.text.or(r.transcript)?;
            let trimmed = body.trim();
            if trimmed.is_empty() {
                return None;
            }
            Some(TranscriptMessage {
                id: r.id,
                sender_id: r.sender_id,
                sender_name: r.sender_name,
                reply_to_id: r.reply_to_id,
                sent_by_twin: r.sent_by_twin,
                text: trimmed.to_owned(),
            })
        })
        .collect();

    let transcript = build_numbered_transcript(&chronological_msgs, target_user_id, &owner_name);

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
            "\nOwner's partial draft prefix (return a single bubble continuing seamlessly starting with this exact prefix):\n{prefix}\n"
        ),
        None => String::new(),
    };

    let history_section = if transcript.history_lines.is_empty() {
        "(нет более ранней истории)".to_owned()
    } else {
        transcript.history_lines.join("\n")
    };

    let new_incoming_section = if !transcript.new_incoming_lines.is_empty() {
        transcript.new_incoming_lines.join("\n")
    } else if let Some(incoming) = latest_incoming_text
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        format!("СОБЕСЕДНИК ({peer_name}): {incoming}")
    } else {
        format!(
            "(нет новых входящих — предложи естественное следующее сообщение для {peer_name} по контексту)"
        )
    };

    let user_prompt = format!(
        "=== LAYER 1: OWNER IDENTITY & STYLE DNA ===\n\
         Owner: {owner_name} (gender={}; bio={})\n\
         Owner custom persona instructions: {}\n\
         Learned style rules: {persona_style_rules}\n\
         Public facts: {persona_public_facts}\n\
         Behavioral Style DNA (auto-computed from last 30 human messages): {}\n\
         Recent human messages by owner in this chat (for tone/style):\n{}\n\
         Previously accepted ghost-text drafts:\n{}\n\n\
         === LAYER 2: PEER & RELATIONSHIP ===\n\
         Peer: {peer_name} (gender={}; bio={})\n\
         Relationship context: {relationship_block}\n\
         Grammatical gender rules:\n{gender_guidance}\n\n\
         === LAYER 3: GROUNDED MEMORY & NUMBERED CONVERSATION ===\n\
         Current chat memories:\n{}\n\
         Shareable facts from owner's other chats:\n{}\n\n\
         Ранее в переписке (история для контекста):\n{history_section}\n\n\
         НОВЫЕ входящие сообщения собеседника (ждут твоего ответа):\n{new_incoming_section}\n{prefix_instruction}\n\
         Respond with strict JSON ONLY: {{\"replies\": [{{\"reply_to\": \"mN\"|null, \"text\": \"...\"}}], \"needs_owner\": bool, \"handoff_reason\": string|null}}",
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
    );

    let llm_resp = state
        .ai
        .llm
        .complete_json(TWIN_SYSTEM_PROMPT, &user_prompt)
        .await?;

    let mut decision = parse_twin_decision_with_aliases(&llm_resp, &transcript.alias_to_uuid);
    if let Some(prefix) = draft_prefix
        .map(str::trim_start)
        .filter(|s| !s.trim().is_empty())
    {
        if let Some(first_bubble) = decision.replies.first_mut() {
            let prefix_trimmed = prefix.trim_end();
            let prefix_lower = prefix_trimmed.to_lowercase();
            let reply_lower = first_bubble.text.to_lowercase();
            if !reply_lower.starts_with(&prefix_lower) {
                let needs_space = !prefix.ends_with(char::is_whitespace)
                    && !first_bubble
                        .text
                        .starts_with([',', '.', '!', '?', ':', ';', ')', ' ']);
                first_bubble.text = if needs_space {
                    format!("{prefix_trimmed} {}", first_bubble.text.trim_start())
                } else {
                    format!("{prefix}{}", first_bubble.text.trim_start())
                };
            }
            decision.reply = decision.combined_ghost_text();
        }
    }
    Ok(decision)
}

async fn insert_twin_message(
    state: &AppState,
    chat_id: Uuid,
    twin_owner_id: Uuid,
    thread_id: Option<Uuid>,
    reply_to_id: Option<Uuid>,
    text: &str,
) -> Option<MessageDto> {
    let inserted = match sqlx::query!(
        r#"
        INSERT INTO messages (chat_id, sender_id, thread_id, reply_to_id, kind, text, sent_by_twin, delivery_status)
        VALUES ($1, $2, $3, $4, 'text', $5, TRUE, 'sent')
        RETURNING id
        "#,
        chat_id,
        twin_owner_id,
        thread_id,
        reply_to_id,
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
        assert!(TWIN_SYSTEM_PROMPT.contains("ROLE ACCURACY & ANTI-ECHO"));
        assert!(TWIN_SYSTEM_PROMPT.contains("ANTI-ESCALATION & CONFLICT PROTECTION"));
        assert!(TWIN_SYSTEM_PROMPT.contains("Собеседник на эмоциях / конфликт"));
    }

    #[test]
    fn build_numbered_transcript_separates_history_new_incoming_and_reply_quotes() {
        let owner_id = Uuid::new_v4();
        let peer_id = Uuid::new_v4();
        let m1_id = Uuid::new_v4();
        let m2_id = Uuid::new_v4();
        let m3_id = Uuid::new_v4();
        let m4_id = Uuid::new_v4();

        let msgs = vec![
            TranscriptMessage {
                id: m1_id,
                sender_id: owner_id,
                sender_name: "Amir".to_owned(),
                reply_to_id: None,
                sent_by_twin: false,
                text: "Меня вчера собака укусила, поставили прививки на 0, 3 и 7 день".to_owned(),
            },
            TranscriptMessage {
                id: m2_id,
                sender_id: peer_id,
                sender_name: "Ангелина".to_owned(),
                reply_to_id: Some(m1_id),
                sent_by_twin: false,
                text: "Ого, бедный! Когда следующая прививка?".to_owned(),
            },
            TranscriptMessage {
                id: m3_id,
                sender_id: peer_id,
                sender_name: "Ангелина".to_owned(),
                reply_to_id: None,
                sent_by_twin: false,
                text: "А как вообще это произошло?".to_owned(),
            },
            TranscriptMessage {
                id: m4_id,
                sender_id: peer_id,
                sender_name: "Ангелина".to_owned(),
                reply_to_id: None,
                sent_by_twin: false,
                text: "   ".to_owned(), // blank skipped
            },
        ];

        let transcript = build_numbered_transcript(&msgs, owner_id, "Amir");
        assert_eq!(transcript.history_lines.len(), 1);
        assert!(transcript.history_lines[0].starts_with("[m1] ТЫ (Amir):"));
        assert_eq!(transcript.new_incoming_lines.len(), 2);
        assert!(transcript.new_incoming_lines[0]
            .contains("[m2] СОБЕСЕДНИК (Ангелина, ответ на m1 \"Меня вчера собака укусила"));
        assert!(transcript.new_incoming_lines[1].starts_with("[m3] СОБЕСЕДНИК (Ангелина):"));
        assert_eq!(transcript.alias_to_uuid.get("m1"), Some(&m1_id));
        assert_eq!(transcript.alias_to_uuid.get("m2"), Some(&m2_id));
        assert_eq!(transcript.alias_to_uuid.get("m3"), Some(&m3_id));
        assert!(!transcript.alias_to_uuid.contains_key("m4"));
    }

    #[test]
    fn parse_twin_decision_supports_multi_bubble_reply_to_mapping_and_partial_handoff() {
        let m2_id = Uuid::new_v4();
        let m3_id = Uuid::new_v4();
        let mut aliases = HashMap::new();
        aliases.insert("m2".to_owned(), m2_id);
        aliases.insert("m3".to_owned(), m3_id);

        let decision = parse_twin_decision_with_aliases(
            &json!({
                "replies": [
                    { "reply_to": "M2", "text": "следующая прививка на 3 день" },
                    { "reply_to": "m999", "text": "потом ещё на 7-й" },
                    { "reply_to": null, "text": "третий пузырёк" },
                    { "reply_to": "m3", "text": "четвёртый должен быть отброшен (cap 3)" }
                ],
                "needs_owner": true,
                "handoff_reason": "Собеседник спросил, как именно укусила собака — этого нет в истории"
            }),
            &aliases,
        );

        assert!(decision.should_reply);
        assert_eq!(decision.replies.len(), MAX_TWIN_REPLIES_PER_TURN);
        assert_eq!(decision.replies[0].reply_to_id, Some(m2_id));
        assert_eq!(decision.replies[0].text, "следующая прививка на 3 день");
        // Foreign/unknown alias safely falls back to None.
        assert_eq!(decision.replies[1].reply_to_id, None);
        assert_eq!(decision.replies[1].text, "потом ещё на 7-й");
        assert_eq!(decision.replies[2].reply_to_id, None);
        // Partial answer + simultaneous owner handoff preserved!
        assert!(decision.needs_owner);
        assert_eq!(
            decision.handoff_reason.as_deref(),
            Some("Собеседник спросил, как именно укусила собака — этого нет в истории")
        );
        assert_eq!(
            decision.combined_ghost_text().as_deref(),
            Some("следующая прививка на 3 день потом ещё на 7-й третий пузырёк")
        );
    }

    #[test]
    fn parse_twin_decision_handles_anti_escalation_empty_replies_handoff() {
        let decision = parse_twin_decision_with_aliases(
            &json!({
                "replies": [],
                "needs_owner": true,
                "handoff_reason": "Собеседник на эмоциях / конфликт — лучше ответить лично"
            }),
            &HashMap::new(),
        );
        assert!(!decision.should_reply);
        assert!(decision.replies.is_empty());
        assert!(decision.combined_ghost_text().is_none());
        assert!(decision.needs_owner);
        assert_eq!(
            decision.handoff_reason.as_deref(),
            Some("Собеседник на эмоциях / конфликт — лучше ответить лично")
        );
    }

    #[test]
    fn analyze_user_style_with_rhythm_computes_burstiness_casing_periods_and_markers() {
        let chat_a = Uuid::new_v4();
        let t0 = DateTime::<Utc>::from_timestamp(1_700_000_000, 0).unwrap();
        // Turn 1: 3 rapid short messages (0s, +15s, +30s)
        // Turn 2: 2 rapid short messages (+600s, +620s)
        // Total = 5 messages / 2 turns => avg_burst_size = 2.5
        let samples = vec![
            (chat_a, t0, "блин ну ладно)".to_owned()),
            (
                chat_a,
                t0 + chrono::Duration::seconds(15),
                "короче щас посмотрю)".to_owned(),
            ),
            (
                chat_a,
                t0 + chrono::Duration::seconds(30),
                "блин реально странно".to_owned(),
            ),
            (
                chat_a,
                t0 + chrono::Duration::seconds(600),
                "короче всё норм".to_owned(),
            ),
            (
                chat_a,
                t0 + chrono::Duration::seconds(620),
                "Окей.".to_owned(),
            ),
        ];

        let profile = analyze_user_style_with_rhythm(&samples);
        assert_eq!(profile.sample_count, 5);
        assert!((profile.avg_burst_size - 2.5).abs() < 0.01);
        assert!((profile.capitalization_rate - 0.2).abs() < 0.01);
        assert!((profile.trailing_period_rate - 0.2).abs() < 0.01);
        assert!(profile.mostly_lowercase);
        assert!(!profile.uses_terminal_punctuation);
        assert!(profile.uses_closing_brackets);
        assert!(profile.common_markers.contains(&"блин".to_owned()));
        assert!(profile.common_markers.contains(&"короче".to_owned()));
        assert!(profile.common_markers.contains(&")".to_owned()));
        let summary = profile.format_summary();
        assert!(summary.contains("multi-message bursts"));
        assert!(summary.contains("2.5"));
        assert!(summary.contains("frequent markers"));
    }

    #[test]
    fn twin_pregate_short_circuits_conflict_and_trivial_ack_and_allows_normal_messages() {
        use crate::ai::decisions::DecisionAnswer;

        let conflict = DecisionResponse {
            answers: HashMap::from([
                (
                    "is_conflict".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.85,
                        confidence: None,
                    },
                ),
                (
                    "needs_reply".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.90,
                        confidence: None,
                    },
                ),
            ]),
        };
        assert_eq!(
            evaluate_twin_pregate(&conflict),
            TwinPreGateOutcome::ConflictHandoff {
                reason: TWIN_CONFLICT_HANDOFF_REASON.to_owned()
            }
        );

        let trivial = DecisionResponse {
            answers: HashMap::from([
                (
                    "is_conflict".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.02,
                        confidence: None,
                    },
                ),
                (
                    "needs_reply".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.12,
                        confidence: None,
                    },
                ),
            ]),
        };
        assert_eq!(
            evaluate_twin_pregate(&trivial),
            TwinPreGateOutcome::SkipTrivial
        );

        let normal = DecisionResponse {
            answers: HashMap::from([
                (
                    "is_conflict".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.10,
                        confidence: None,
                    },
                ),
                (
                    "needs_reply".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.88,
                        confidence: None,
                    },
                ),
            ]),
        };
        assert_eq!(evaluate_twin_pregate(&normal), TwinPreGateOutcome::Proceed);

        // Missing keys fail open to Proceed (never drops normal flow).
        let empty = DecisionResponse {
            answers: HashMap::new(),
        };
        assert_eq!(evaluate_twin_pregate(&empty), TwinPreGateOutcome::Proceed);
    }

    #[test]
    fn handoff_reasons_match_chat_language() {
        assert!(!is_cyrillic_dominant("How did the dog even bite you?"));
        assert!(is_cyrillic_dominant("Как тебя вообще собака укусила?"));
        assert!(
            conflict_handoff_reason_for_text("Stop talking nonsense!").is_ascii()
                || !is_cyrillic_dominant(&conflict_handoff_reason_for_text(
                    "Stop talking nonsense!"
                ))
        );
        assert!(is_cyrillic_dominant(&conflict_handoff_reason_for_text(
            "Ты вообще издеваешься?!"
        )));
        assert!(!is_cyrillic_dominant(
            &missing_context_handoff_reason_for_text("Wait what happened?")
        ));
        assert!(is_cyrillic_dominant(
            &missing_context_handoff_reason_for_text("А что случилось?")
        ));
    }
}
