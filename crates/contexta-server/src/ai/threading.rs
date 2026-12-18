//! Embedding persistence, debounced batch clustering, and semantic auto-threading over `pgvector`.

use chrono::{DateTime, Duration, Utc};
use contexta_common::{ServerEvent, ThreadDto};
use pgvector::Vector;
use uuid::Uuid;

use crate::ai::openai::normalize_embedding;
use crate::ai::traits::AiError;
use crate::ai::EMBEDDING_DIM;
use crate::chats;
use crate::messages;
use crate::state::AppState;

/// Number of rotating accent colors for semantic threads (`0..8`).
pub const THREAD_COLOR_PALETTE_SIZE: u8 = 8;

/// Window in minutes during which the most recently updated thread counts as actively ongoing.
pub const ACTIVE_THREAD_WINDOW_MINS: i64 = 10;

/// Character count ceiling below which messages in an active thread stay grouped without LLM calls.
pub const SHORT_CONTINUITY_MAX_CHARS: usize = 45;

/// Relaxed cosine similarity threshold for continuing an active thread updated in the last 10 minutes.
pub const ACTIVE_THREAD_CONTINUITY_SIMILARITY: f32 = 0.45;

/// Minimum character count required for a message to spawn a new thread when an existing 24h thread exists.
pub const SUBSTANTIVE_THREAD_MIN_CHARS: usize = 25;

/// Seconds to wait after the last message in a burst before running batched auto-threading.
pub const THREAD_BATCH_DEBOUNCE_SECS: u64 = 8;

/// Flush batched auto-threading immediately once this many unclustered topical messages accumulate.
pub const THREAD_BATCH_IMMEDIATE_THRESHOLD: usize = 4;

const TOPIC_TITLE_SYSTEM_PROMPT: &str = "Generate a concise 2 to 4 word topic title summarizing the chat discussion.\n\
CRITICAL RULES:\n\
- Respond STRICTLY in a SINGLE language matching the messages: if the messages are in Russian, output ONLY Russian Cyrillic words. NEVER output bilingual translations, parenthetical English, or mixed Cyrillic+Latin titles.\n\
- Use 2 to 4 natural words describing the concrete topic, task, or plan.\n\
- Output ONLY the plain title text: no quotes, no markdown, no bullets, no prefixes, no trailing punctuation.";

const SMALL_TALK_PHRASES: &[&str] = &[
    "привет",
    "прив",
    "приветик",
    "хай",
    "ку",
    "здорово",
    "здравствуй",
    "здравствуйте",
    "доброе утро",
    "добрый день",
    "добрый вечер",
    "спокойной ночи",
    "пока",
    "до свидания",
    "до связи",
    "как дела",
    "как ты",
    "как сам",
    "как сама",
    "что делаешь",
    "чем занимаешься",
    "чё как",
    "че как",
    "норм",
    "нормально",
    "всё норм",
    "все норм",
    "всё хорошо",
    "все хорошо",
    "отлично",
    "супер",
    "класс",
    "круто",
    "ок",
    "окей",
    "оки",
    "хорошо",
    "ладно",
    "понял",
    "поняла",
    "понятно",
    "ясно",
    "ага",
    "угу",
    "да",
    "нет",
    "неа",
    "спасибо",
    "спс",
    "благодарю",
    "пожалуйста",
    "пж",
    "хаха",
    "ахах",
    "ахаха",
    "лол",
    "кек",
    "ммм",
    "хм",
    "hi",
    "hello",
    "hey",
    "yo",
    "sup",
    "how are you",
    "good morning",
    "good afternoon",
    "good evening",
    "good night",
    "bye",
    "goodbye",
    "see ya",
    "ok",
    "okay",
    "k",
    "kk",
    "got it",
    "understood",
    "sure",
    "yes",
    "yeah",
    "yep",
    "no",
    "nope",
    "thanks",
    "thank you",
    "thx",
    "ty",
    "np",
    "cool",
    "nice",
    "great",
    "awesome",
    "lol",
    "lmao",
    "haha",
    "hahaha",
];

const SMALL_TALK_WORDS: &[&str] = &[
    "привет",
    "прив",
    "приветик",
    "хай",
    "ку",
    "здорово",
    "здравствуй",
    "здравствуйте",
    "доброе",
    "добрый",
    "утро",
    "день",
    "вечер",
    "спокойной",
    "ночи",
    "пока",
    "как",
    "дела",
    "ты",
    "у",
    "тебя",
    "все",
    "всё",
    "норм",
    "нормально",
    "отлично",
    "супер",
    "класс",
    "круто",
    "ок",
    "окей",
    "оки",
    "хорошо",
    "ладно",
    "понял",
    "поняла",
    "понятно",
    "ясно",
    "ага",
    "угу",
    "да",
    "нет",
    "неа",
    "спасибо",
    "спс",
    "благодарю",
    "пожалуйста",
    "пж",
    "хаха",
    "ахах",
    "ахаха",
    "лол",
    "кек",
    "hi",
    "hello",
    "hey",
    "yo",
    "how",
    "are",
    "you",
    "doing",
    "good",
    "morning",
    "night",
    "bye",
    "ok",
    "okay",
    "got",
    "it",
    "sure",
    "yes",
    "yeah",
    "yep",
    "no",
    "nope",
    "thanks",
    "thank",
    "thx",
    "cool",
    "nice",
    "great",
    "lol",
    "haha",
];

/// Lightweight descriptor of an existing recent thread used by [`select_thread_to_join`].
#[derive(Debug, Clone)]
pub struct ThreadCandidate {
    pub id: Uuid,
    pub updated_at: DateTime<Utc>,
    pub similarity: f32,
}

/// Returns `true` when `text` is casual small talk, a greeting, or short filler that should
/// remain uncategorized (`thread_id = NULL`) rather than creating or polluting a topical thread.
pub fn is_casual_small_talk(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }

    let normalized_tokens: Vec<String> = trimmed
        .split_whitespace()
        .map(|tok| {
            tok.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|tok| !tok.is_empty())
        .collect();

    if normalized_tokens.is_empty() {
        return true;
    }

    let joined = normalized_tokens.join(" ");
    if SMALL_TALK_PHRASES.contains(&joined.as_str()) {
        return true;
    }

    // Multi-word combinations made exclusively of greetings/acknowledgments (e.g., "Привет, как дела?", "Ок, понял, спасибо!").
    if normalized_tokens.len() <= 5
        && normalized_tokens
            .iter()
            .all(|tok| SMALL_TALK_WORDS.contains(&tok.as_str()))
    {
        return true;
    }

    // Single short non-numeric filler token (<= 3 chars, e.g. "да", "ок", "+1" excluded by digit check).
    if normalized_tokens.len() == 1
        && normalized_tokens[0].chars().count() <= 3
        && !normalized_tokens[0].chars().any(|c| c.is_ascii_digit())
    {
        return true;
    }

    false
}

/// Rotates thread accent color index across `0..8`.
pub fn next_color_idx(existing_thread_count: i64) -> u8 {
    existing_thread_count.rem_euclid(i64::from(THREAD_COLOR_PALETTE_SIZE)) as u8
}

/// Converts a `pgvector` cosine distance (`1 - cos_sim`) into cosine similarity in `[-1.0, 1.0]`.
pub fn cosine_similarity_from_distance(distance: f64) -> f32 {
    (1.0 - distance).clamp(-1.0, 1.0) as f32
}

/// Computes cosine similarity directly between two unit-normalized vectors.
pub fn cosine_similarity_vecs(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f64 = a
        .iter()
        .zip(b.iter())
        .map(|(&x, &y)| f64::from(x) * f64::from(y))
        .sum();
    (dot as f32).clamp(-1.0, 1.0)
}

/// Returns `true` when `similarity` meets or exceeds the configured auto-threading threshold.
pub fn should_join_thread(similarity: f32, threshold: f32) -> bool {
    similarity.is_finite() && similarity >= threshold
}

/// Chooses whether a message should attach to an existing recent thread (returning its index in
/// `recent_threads`, which must be ordered newest-first by `updated_at`) or spawn a new thread
/// (`None`).
pub fn select_thread_to_join(
    message: &str,
    recent_threads: &[ThreadCandidate],
    now: DateTime<Utc>,
    threshold: f32,
) -> Option<usize> {
    if recent_threads.is_empty() {
        return None;
    }

    let char_len = message.trim().chars().count();
    let active_cutoff = now - Duration::minutes(ACTIVE_THREAD_WINDOW_MINS);

    // 1. Conversational continuity with the most recent active thread (updated within 10 minutes).
    let most_recent = &recent_threads[0];
    if most_recent.updated_at >= active_cutoff
        && (char_len < SHORT_CONTINUITY_MAX_CHARS
            || should_join_thread(most_recent.similarity, ACTIVE_THREAD_CONTINUITY_SIMILARITY))
    {
        return Some(0);
    }

    // 2. Semantic match against any thread updated within the last 24 hours.
    let best_match = recent_threads
        .iter()
        .enumerate()
        .filter(|(_, c)| should_join_thread(c.similarity, threshold))
        .max_by(|(_, a), (_, b)| a.similarity.total_cmp(&b.similarity))
        .map(|(idx, _)| idx);

    if best_match.is_some() {
        return best_match;
    }

    // 3. Only spawn a new thread if the message is substantive (>= 25 chars); otherwise attach to
    // the most recent existing 24h thread.
    if char_len < SUBSTANTIVE_THREAD_MIN_CHARS {
        return Some(0);
    }

    None
}

/// Updates a thread's running average centroid with `new_vec` and re-normalizes to unit length.
pub fn update_running_centroid(
    old_centroid: &[f32],
    old_count: i32,
    new_vec: &[f32],
) -> Result<Vec<f32>, AiError> {
    if old_centroid.len() != EMBEDDING_DIM || new_vec.len() != EMBEDDING_DIM {
        return Err(AiError::InvalidDimension {
            expected: EMBEDDING_DIM,
            actual: old_centroid.len().min(new_vec.len()),
        });
    }

    let weight = f64::from(old_count.max(1));
    let total = weight + 1.0;
    let combined: Vec<f32> = old_centroid
        .iter()
        .zip(new_vec.iter())
        .map(|(&old_v, &new_v)| ((f64::from(old_v) * weight + f64::from(new_v)) / total) as f32)
        .collect();

    normalize_embedding(combined)
}

fn is_cyrillic_char(c: char) -> bool {
    ('\u{0400}'..='\u{04FF}').contains(&c)
}

fn has_cyrillic(s: &str) -> bool {
    s.chars().any(is_cyrillic_char)
}

fn has_latin(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_alphabetic())
}

/// Produces a clean fallback topic title from the first few words of `text`.
pub fn fallback_topic_title(text: &str) -> String {
    let words: Vec<&str> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-'))
        .filter(|w| !w.is_empty())
        .take(4)
        .collect();
    if words.is_empty() {
        return if has_cyrillic(text) {
            "Обсуждение темы".to_owned()
        } else {
            "General Topic".to_owned()
        };
    }
    let joined = words.join(" ");
    joined.chars().take(48).collect()
}

/// Sanitizes an LLM-generated topic title into a short single-line, single-language label.
///
/// Strips quotes/markdown/bilingual parentheticals and removes trailing English translations
/// (e.g. `"обеспечение документации defense documentation"` -> `"обеспечение документации"`)
/// when the source conversation is in Russian.
pub fn sanitize_topic_title(raw: &str, fallback_source: &str) -> String {
    let first_line = raw
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default();

    // Strip common prefixes and parenthetical / slash bilingual duplicates.
    let without_prefix = first_line
        .trim_start_matches(['•', '-', '*', '#', ' '])
        .trim_start_matches("Тема:")
        .trim_start_matches("Title:")
        .trim();

    let without_paren = without_prefix
        .split(['(', '['])
        .next()
        .unwrap_or(without_prefix);
    let without_slash = without_paren.split('/').next().unwrap_or(without_paren);
    let cleaned = without_slash
        .trim()
        .trim_matches(['"', '\'', '`', '.', ':', '-', '—', '«', '»']);

    if cleaned.is_empty() {
        return fallback_topic_title(fallback_source);
    }

    let source_is_russian = has_cyrillic(fallback_source);
    let source_is_latin_only = !source_is_russian && has_latin(fallback_source);

    let tokens: Vec<&str> = cleaned.split_whitespace().collect();
    let filtered_tokens: Vec<&str> = if source_is_russian {
        // Keep Cyrillic (and numeric) words; drop extraneous English translation tokens when Russian exists.
        if has_cyrillic(cleaned) {
            tokens
                .into_iter()
                .filter(|tok| !has_latin(tok) || has_cyrillic(tok))
                .take(4)
                .collect()
        } else {
            // Model ignored language instruction completely -> fall back to source Russian words.
            return fallback_topic_title(fallback_source);
        }
    } else if source_is_latin_only {
        if has_latin(cleaned) {
            tokens
                .into_iter()
                .filter(|tok| !has_cyrillic(tok))
                .take(4)
                .collect()
        } else {
            return fallback_topic_title(fallback_source);
        }
    } else {
        tokens.into_iter().take(4).collect()
    };

    if filtered_tokens.is_empty() {
        return fallback_topic_title(fallback_source);
    }

    filtered_tokens.join(" ").chars().take(60).collect()
}

/// Embeds `content` and persists `messages.embedding` in PostgreSQL without blocking on threading.
pub async fn persist_message_embedding(
    state: &AppState,
    message_id: Uuid,
    content: &str,
) -> Option<Vec<f32>> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return None;
    }

    let embedding = match state.ai.embeddings.embed(trimmed).await {
        Ok(vec) => vec,
        Err(AiError::Disabled) => return None,
        Err(err) => {
            tracing::warn!(%message_id, error = %err, "failed to embed message");
            return None;
        }
    };

    let pg_vec = Vector::from(embedding.clone());
    if let Err(err) = sqlx::query!(
        r#"
        UPDATE messages
        SET embedding = $2
        WHERE id = $1
        "#,
        message_id,
        pg_vec as Vector
    )
    .execute(&state.db)
    .await
    {
        tracing::warn!(%message_id, error = %err, "failed to persist message embedding");
        return None;
    }

    Some(embedding)
}

/// Embeds `content`, stores `messages.embedding`, and either leaves casual small talk uncategorized
/// (`thread_id = NULL`), attaches to an existing recent thread, or creates a new single-language thread.
pub async fn embed_and_assign_thread(
    state: &AppState,
    message_id: Uuid,
    chat_id: Uuid,
    content: &str,
) -> Option<Uuid> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return None;
    }

    let embedding = persist_message_embedding(state, message_id, trimmed).await?;

    // Check if message already has an explicit thread_id (e.g. user replied inside a thread).
    let existing_msg_thread = sqlx::query!(
        r#"
        SELECT thread_id
        FROM messages
        WHERE id = $1
        "#,
        message_id
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten()
    .and_then(|r| r.thread_id);

    if let Some(tid) = existing_msg_thread {
        return Some(tid);
    }

    // Leave casual small talk / filler uncategorized (`thread_id = NULL`).
    if is_casual_small_talk(trimmed) {
        return None;
    }

    assign_group_to_thread(
        state,
        chat_id,
        &[(message_id, trimmed.to_owned(), embedding)],
    )
    .await
}

/// Evaluates all recent unthreaded topical messages in `chat_id` in a single batched pass,
/// clustering related burst messages together and leaving casual small talk with `thread_id = NULL`.
pub async fn cluster_chat_batch(state: &AppState, chat_id: Uuid) -> usize {
    let unthreaded = match sqlx::query!(
        r#"
        SELECT
            id,
            text,
            transcript,
            embedding AS "embedding!: Vector",
            created_at
        FROM messages
        WHERE chat_id = $1
          AND thread_id IS NULL
          AND embedding IS NOT NULL
          AND deleted_at IS NULL
          AND created_at >= NOW() - INTERVAL '24 hours'
        ORDER BY created_at ASC
        LIMIT 20
        "#,
        chat_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            tracing::warn!(%chat_id, error = %err, "failed querying unthreaded batch messages");
            return 0;
        }
    };

    // Filter out casual small talk (keep their thread_id = NULL).
    let topical: Vec<(Uuid, String, Vec<f32>)> = unthreaded
        .into_iter()
        .filter_map(|row| {
            let content = match (row.text, row.transcript) {
                (Some(t), Some(tr)) if !t.trim().is_empty() && !tr.trim().is_empty() => {
                    format!("{t}\n{tr}")
                }
                (Some(t), _) if !t.trim().is_empty() => t,
                (_, Some(tr)) if !tr.trim().is_empty() => tr,
                _ => return None,
            };
            let trimmed = content.trim();
            if is_casual_small_talk(trimmed) {
                return None;
            }
            Some((
                row.id,
                trimmed.to_owned(),
                row.embedding.as_slice().to_vec(),
            ))
        })
        .collect();

    if topical.is_empty() {
        return 0;
    }

    // Group burst messages that are semantically close to each other so one LLM naming call serves the burst.
    type EmbeddedMessage = (Uuid, String, Vec<f32>);
    let mut local_clusters: Vec<(Vec<f32>, Vec<EmbeddedMessage>)> = Vec::new();
    let cluster_threshold = state
        .ai
        .config
        .thread_similarity_threshold
        .min(ACTIVE_THREAD_CONTINUITY_SIMILARITY);

    for item in topical {
        let matched_idx = local_clusters
            .iter()
            .enumerate()
            .filter_map(|(idx, (centroid, _))| {
                let sim = cosine_similarity_vecs(centroid, &item.2);
                should_join_thread(sim, cluster_threshold).then_some((idx, sim))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(idx, _)| idx);

        if let Some(idx) = matched_idx {
            let (centroid, items) = &mut local_clusters[idx];
            if let Ok(updated) = update_running_centroid(centroid, items.len() as i32, &item.2) {
                *centroid = updated;
            }
            items.push(item);
        } else {
            let centroid = item.2.clone();
            local_clusters.push((centroid, vec![item]));
        }
    }

    let mut assigned_count = 0usize;
    for (_, group) in local_clusters {
        let len = group.len();
        if assign_group_to_thread(state, chat_id, &group)
            .await
            .is_some()
        {
            assigned_count += len;
        }
    }

    assigned_count
}

async fn assign_group_to_thread(
    state: &AppState,
    chat_id: Uuid,
    group: &[(Uuid, String, Vec<f32>)],
) -> Option<Uuid> {
    if group.is_empty() {
        return None;
    }

    // Compute unit centroid of the group and combined text for continuity/naming.
    let mut group_centroid = group[0].2.clone();
    for (idx, (_, _, vec)) in group.iter().enumerate().skip(1) {
        if let Ok(updated) = update_running_centroid(&group_centroid, idx as i32, vec) {
            group_centroid = updated;
        }
    }

    let combined_text: String = group
        .iter()
        .map(|(_, text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let query_vec = Vector::from(group_centroid.clone());
    let recent_rows = match sqlx::query!(
        r#"
        SELECT
            id,
            title,
            summary,
            color_idx,
            message_count,
            updated_at,
            centroid AS "centroid!: Vector",
            (centroid <=> $2) AS "distance!: f64"
        FROM threads
        WHERE chat_id = $1
          AND centroid IS NOT NULL
          AND updated_at >= NOW() - INTERVAL '24 hours'
        ORDER BY updated_at DESC
        LIMIT 25
        "#,
        chat_id,
        query_vec as Vector
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            tracing::warn!(%chat_id, error = %err, "failed querying recent threads for auto-threading");
            return None;
        }
    };

    let members = chats::chat_member_ids(&state.db, chat_id)
        .await
        .unwrap_or_default();

    let candidates: Vec<ThreadCandidate> = recent_rows
        .iter()
        .map(|row| ThreadCandidate {
            id: row.id,
            updated_at: row.updated_at,
            similarity: cosine_similarity_from_distance(row.distance),
        })
        .collect();

    if let Some(selected_idx) = select_thread_to_join(
        &combined_text,
        &candidates,
        Utc::now(),
        state.ai.config.thread_similarity_threshold,
    ) {
        let candidate = &recent_rows[selected_idx];
        let mut new_centroid = candidate.centroid.as_slice().to_vec();
        let mut running_count = candidate.message_count;
        for (_, _, vec) in group {
            if let Ok(updated) = update_running_centroid(&new_centroid, running_count, vec) {
                new_centroid = updated;
                running_count += 1;
            }
        }
        let new_centroid_vec = Vector::from(new_centroid);
        let added_count = i32::try_from(group.len()).unwrap_or(1);

        let updated_thread = sqlx::query!(
            r#"
            UPDATE threads
            SET
                centroid = $2,
                message_count = message_count + $3,
                last_message_at = NOW(),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, chat_id, title, summary, color_idx, message_count, last_message_at
            "#,
            candidate.id,
            new_centroid_vec as Vector,
            added_count
        )
        .fetch_one(&state.db)
        .await;

        for (message_id, _, _) in group {
            if let Err(err) = sqlx::query!(
                r#"
                UPDATE messages
                SET thread_id = $2
                WHERE id = $1
                "#,
                *message_id,
                candidate.id
            )
            .execute(&state.db)
            .await
            {
                tracing::warn!(%message_id, error = %err, "failed assigning existing thread_id");
            }
        }

        if let Ok(th) = updated_thread {
            state
                .ws
                .broadcast_to_users(
                    &members,
                    ServerEvent::ThreadUpdated {
                        thread: ThreadDto {
                            id: th.id,
                            chat_id: th.chat_id,
                            title: th.title,
                            summary: th.summary,
                            color_idx: u8::try_from(th.color_idx).unwrap_or(0),
                            message_count: u32::try_from(th.message_count).unwrap_or(0),
                            last_message_at: th.last_message_at,
                        },
                    },
                )
                .await;
        }

        for (message_id, _, _) in group {
            if let Ok(Some(msg_dto)) = messages::fetch_message_dto(&state.db, *message_id).await {
                state
                    .ws
                    .broadcast_to_users(&members, ServerEvent::MessageUpdated { message: msg_dto })
                    .await;
            }
        }

        return Some(candidate.id);
    }

    // Spawn a new semantic thread with one LLM call for the entire cluster.
    let title = match state
        .ai
        .llm
        .complete_text(TOPIC_TITLE_SYSTEM_PROMPT, &combined_text)
        .await
    {
        Ok(raw) => sanitize_topic_title(&raw, &combined_text),
        Err(err) => {
            tracing::debug!(%chat_id, error = %err, "falling back to heuristic topic title");
            fallback_topic_title(&combined_text)
        }
    };

    let existing_count = sqlx::query!(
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

    let color_idx = next_color_idx(existing_count);
    let color_idx_i32 = i32::from(color_idx);
    let initial_count = i32::try_from(group.len()).unwrap_or(1);
    let centroid_vec = Vector::from(group_centroid);

    let inserted = match sqlx::query!(
        r#"
        INSERT INTO threads (chat_id, title, centroid, color_idx, message_count, last_message_at)
        VALUES ($1, $2, $3, $4, $5, NOW())
        RETURNING id, chat_id, title, summary, color_idx, message_count, last_message_at
        "#,
        chat_id,
        title,
        centroid_vec as Vector,
        color_idx_i32,
        initial_count
    )
    .fetch_one(&state.db)
    .await
    {
        Ok(row) => row,
        Err(err) => {
            tracing::warn!(%chat_id, error = %err, "failed inserting new semantic thread");
            return None;
        }
    };

    for (message_id, _, _) in group {
        if let Err(err) = sqlx::query!(
            r#"
            UPDATE messages
            SET thread_id = $2
            WHERE id = $1
            "#,
            *message_id,
            inserted.id
        )
        .execute(&state.db)
        .await
        {
            tracing::warn!(%message_id, error = %err, "failed assigning new thread_id to message");
        }
    }

    let thread_dto = ThreadDto {
        id: inserted.id,
        chat_id: inserted.chat_id,
        title: inserted.title,
        summary: inserted.summary,
        color_idx: u8::try_from(inserted.color_idx).unwrap_or(0),
        message_count: u32::try_from(inserted.message_count).unwrap_or(1),
        last_message_at: inserted.last_message_at,
    };
    state
        .ws
        .broadcast_to_users(&members, ServerEvent::ThreadUpdated { thread: thread_dto })
        .await;

    for (message_id, _, _) in group {
        if let Ok(Some(msg_dto)) = messages::fetch_message_dto(&state.db, *message_id).await {
            state
                .ws
                .broadcast_to_users(&members, ServerEvent::MessageUpdated { message: msg_dto })
                .await;
        }
    }

    Some(inserted.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_similarity_and_threshold_decision() {
        assert!((cosine_similarity_from_distance(0.0) - 1.0).abs() < 1e-6);
        assert!((cosine_similarity_from_distance(0.22) - 0.78).abs() < 1e-6);
        assert!((cosine_similarity_from_distance(1.0) - 0.0).abs() < 1e-6);

        assert!(should_join_thread(0.78, 0.78));
        assert!(should_join_thread(0.95, 0.78));
        assert!(!should_join_thread(0.77, 0.78));
        assert!(!should_join_thread(f32::NAN, 0.78));
    }

    #[test]
    fn running_centroid_averages_and_unit_normalizes() {
        let mut old = vec![0.0f32; EMBEDDING_DIM];
        old[0] = 1.0;

        let mut new_v = vec![0.0f32; EMBEDDING_DIM];
        new_v[1] = 1.0;

        let updated = update_running_centroid(&old, 1, &new_v).expect("centroid update");
        let norm: f32 = updated.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
        assert!((updated[0] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert!((updated[1] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
    }

    #[test]
    fn color_idx_rotates_cleanly_from_zero_to_seven() {
        let seq: Vec<u8> = (0..10).map(next_color_idx).collect();
        assert_eq!(seq, vec![0, 1, 2, 3, 4, 5, 6, 7, 0, 1]);
    }

    #[test]
    fn casual_small_talk_filter_skips_greetings_and_keeps_topical_messages() {
        for casual in [
            "привет",
            "Привет, как дела?",
            "ок",
            "Ок, понял, спасибо!",
            "Хорошо, ладно",
            "хаха",
            "Hi! How are you?",
            "Thanks, got it",
            "   ",
            "👍",
        ] {
            assert!(
                is_casual_small_talk(casual),
                "expected casual small talk: {casual}"
            );
        }

        for topical in [
            "Договорились, сдаём презентацию в пятницу в 18:00",
            "Нужно обновить документацию к защите",
            "Куда сходим на обед сегодня? Хочу рамен",
            "Let us review the Q4 budget numbers",
            "Planning our summer vacation to Italy",
        ] {
            assert!(
                !is_casual_small_talk(topical),
                "expected topical message: {topical}"
            );
        }
    }

    #[test]
    fn topic_title_sanitization_enforces_single_language_and_strips_bilingual_duplicates() {
        assert_eq!(
            sanitize_topic_title("\"Q4 Budget Planning.\"\nextra line", "Q4 budget numbers"),
            "Q4 Budget Planning"
        );
        assert_eq!(
            sanitize_topic_title(
                "обеспечение документации defense documentation",
                "Нужно подготовить документацию к защите"
            ),
            "обеспечение документации"
        );
        assert_eq!(
            sanitize_topic_title(
                "Презентация проекта (Project Presentation)",
                "Сдаём презентацию проекта в пятницу"
            ),
            "Презентация проекта"
        );
        assert_eq!(
            sanitize_topic_title(
                "Project Documentation",
                "Подготовить документацию по релизу"
            ),
            "Подготовить документацию по релизу"
        );
        assert_eq!(
            sanitize_topic_title("   ", "Let us plan the autumn vacation soon"),
            "Let us plan the"
        );
        assert_eq!(fallback_topic_title("   "), "General Topic");
    }

    #[test]
    fn conversational_continuity_groups_short_and_related_messages_without_splitting() {
        let now = Utc::now();
        let active_id = Uuid::new_v4();
        let older_id = Uuid::new_v4();

        let threads = vec![
            ThreadCandidate {
                id: active_id,
                updated_at: now - Duration::minutes(2),
                similarity: 0.12,
            },
            ThreadCandidate {
                id: older_id,
                updated_at: now - Duration::hours(2),
                similarity: 0.10,
            },
        ];

        assert_eq!(
            select_thread_to_join("проверю слайды", &threads, now, 0.55),
            Some(0)
        );

        let related_active = vec![ThreadCandidate {
            id: active_id,
            updated_at: now - Duration::minutes(5),
            similarity: 0.46,
        }];
        let long_msg = "Давай ещё уточним пару важных деталей по нашему текущему плану";
        assert!(long_msg.chars().count() >= SHORT_CONTINUITY_MAX_CHARS);
        assert_eq!(
            select_thread_to_join(long_msg, &related_active, now, 0.55),
            Some(0)
        );

        let topic_shift = "Кстати, куда мы планируем поехать в отпуск в следующем месяце?";
        assert!(topic_shift.chars().count() >= SHORT_CONTINUITY_MAX_CHARS);
        assert_eq!(
            select_thread_to_join(topic_shift, &threads, now, 0.55),
            None
        );

        let stale_threads = vec![ThreadCandidate {
            id: older_id,
            updated_at: now - Duration::hours(2),
            similarity: 0.15,
        }];
        assert_eq!(
            select_thread_to_join("отправлю позже", &stale_threads, now, 0.55),
            Some(0)
        );

        let medium_shift = "Обсудим архитектуру нового сервиса";
        assert!(medium_shift.chars().count() >= SUBSTANTIVE_THREAD_MIN_CHARS);
        assert_eq!(
            select_thread_to_join(medium_shift, &stale_threads, now, 0.55),
            None
        );
    }

    #[test]
    fn topic_title_prompt_enforces_language_matching() {
        assert!(TOPIC_TITLE_SYSTEM_PROMPT.contains("Russian"));
        assert!(TOPIC_TITLE_SYSTEM_PROMPT.contains("SINGLE language"));
    }
}
