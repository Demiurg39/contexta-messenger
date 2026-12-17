//! Embedding persistence and semantic auto-threading over `pgvector` cosine distance.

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

const TOPIC_TITLE_SYSTEM_PROMPT: &str = "Generate a concise 2 to 3 word topic title summarizing the user's message.\n\
CRITICAL RULES:\n\
- Respond STRICTLY in the exact language of the user's message (if the message is in Russian, respond ONLY in Russian; NEVER output English words like \"Good news\" or \"General\" for Russian messages).\n\
- Use 2 to 3 natural words.\n\
- Output ONLY the plain title text: no quotes, no markdown, no prefixes, no trailing punctuation, no English mixing.";

/// Lightweight descriptor of an existing recent thread used by [`select_thread_to_join`].
#[derive(Debug, Clone)]
pub struct ThreadCandidate {
    pub id: Uuid,
    pub updated_at: DateTime<Utc>,
    pub similarity: f32,
}

/// Rotates thread accent color index across `0..8`.
pub fn next_color_idx(existing_thread_count: i64) -> u8 {
    existing_thread_count.rem_euclid(i64::from(THREAD_COLOR_PALETTE_SIZE)) as u8
}

/// Converts a `pgvector` cosine distance (`1 - cos_sim`) into cosine similarity in `[-1.0, 1.0]`.
pub fn cosine_similarity_from_distance(distance: f64) -> f32 {
    (1.0 - distance).clamp(-1.0, 1.0) as f32
}

/// Returns `true` when `similarity` meets or exceeds the configured auto-threading threshold.
pub fn should_join_thread(similarity: f32, threshold: f32) -> bool {
    similarity.is_finite() && similarity >= threshold
}

/// Chooses whether a message should attach to an existing recent thread (returning its index in
/// `recent_threads`, which must be ordered newest-first by `updated_at`) or spawn a new thread
/// (`None`).
///
/// Grouping rules:
/// 1. If the most recent thread was updated within the last 10 minutes AND either the message is
///    short (`< 45` chars) OR has cosine similarity `>= 0.45` to that active thread, attach directly
///    to it without creating a new thread or calling the LLM.
/// 2. Otherwise, if any 24-hour thread meets `similarity >= threshold`, attach to the closest one.
/// 3. Otherwise, only spawn a new thread when the message is substantive (`>= 25` chars) or no
///    24-hour thread exists; short non-substantive messages attach to the most recent 24h thread.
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

/// Produces a clean fallback topic title from the first few words of `text`.
pub fn fallback_topic_title(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().take(4).collect();
    if words.is_empty() {
        return "General Topic".to_owned();
    }
    let joined = words.join(" ");
    joined.chars().take(48).collect()
}

/// Sanitizes an LLM-generated topic title into a short single-line label.
pub fn sanitize_topic_title(raw: &str, fallback_source: &str) -> String {
    let cleaned = raw
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '.' | ':' | '-'));
    if cleaned.is_empty() {
        fallback_topic_title(fallback_source)
    } else {
        cleaned.chars().take(60).collect()
    }
}

/// Embeds `content`, stores `messages.embedding`, and either attaches the message to the closest
/// recent semantic thread or creates a new thread with a generated topic title and rotating color.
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

    let query_vec = Vector::from(embedding.clone());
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
        trimmed,
        &candidates,
        Utc::now(),
        state.ai.config.thread_similarity_threshold,
    ) {
        let candidate = &recent_rows[selected_idx];
        let new_centroid = update_running_centroid(
            candidate.centroid.as_slice(),
            candidate.message_count,
            &embedding,
        )
        .unwrap_or_else(|_| embedding.clone());
        let new_centroid_vec = Vector::from(new_centroid);

        let updated_thread = sqlx::query!(
            r#"
            UPDATE threads
            SET
                centroid = $2,
                message_count = message_count + 1,
                last_message_at = NOW(),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, chat_id, title, summary, color_idx, message_count, last_message_at
            "#,
            candidate.id,
            new_centroid_vec as Vector
        )
        .fetch_one(&state.db)
        .await;

        if let Err(err) = sqlx::query!(
            r#"
            UPDATE messages
            SET thread_id = $2
            WHERE id = $1
            "#,
            message_id,
            candidate.id
        )
        .execute(&state.db)
        .await
        {
            tracing::warn!(%message_id, error = %err, "failed assigning existing thread_id");
            return None;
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

        if let Ok(Some(msg_dto)) = messages::fetch_message_dto(&state.db, message_id).await {
            state
                .ws
                .broadcast_to_users(&members, ServerEvent::MessageUpdated { message: msg_dto })
                .await;
        }

        return Some(candidate.id);
    }

    // Spawn a new semantic thread.
    let title = match state
        .ai
        .llm
        .complete_text(TOPIC_TITLE_SYSTEM_PROMPT, trimmed)
        .await
    {
        Ok(raw) => sanitize_topic_title(&raw, trimmed),
        Err(err) => {
            tracing::debug!(%message_id, error = %err, "falling back to heuristic topic title");
            fallback_topic_title(trimmed)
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
    let centroid_vec = Vector::from(embedding);

    let inserted = match sqlx::query!(
        r#"
        INSERT INTO threads (chat_id, title, centroid, color_idx, message_count, last_message_at)
        VALUES ($1, $2, $3, $4, 1, NOW())
        RETURNING id, chat_id, title, summary, color_idx, message_count, last_message_at
        "#,
        chat_id,
        title,
        centroid_vec as Vector,
        color_idx_i32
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

    if let Err(err) = sqlx::query!(
        r#"
        UPDATE messages
        SET thread_id = $2
        WHERE id = $1
        "#,
        message_id,
        inserted.id
    )
    .execute(&state.db)
    .await
    {
        tracing::warn!(%message_id, error = %err, "failed assigning new thread_id to message");
        return None;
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

    if let Ok(Some(msg_dto)) = messages::fetch_message_dto(&state.db, message_id).await {
        state
            .ws
            .broadcast_to_users(&members, ServerEvent::MessageUpdated { message: msg_dto })
            .await;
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
    fn topic_title_sanitization_and_fallback() {
        assert_eq!(
            sanitize_topic_title("\"Q4 Budget Planning.\"\nextra line", "ignored"),
            "Q4 Budget Planning"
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

        // Active thread updated 2 minutes ago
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

        // Short casual follow-up (< 45 chars) attaches to active 10m thread even with low similarity
        assert_eq!(
            select_thread_to_join("привет, как дела?", &threads, now, 0.55),
            Some(0)
        );
        assert_eq!(select_thread_to_join("ок", &threads, now, 0.55), Some(0));

        // Substantive message (>= 45 chars) with relaxed similarity >= 0.45 still joins active thread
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

        // Substantive topic shift (>= 45 chars and similarity < 0.45) spawns a new thread
        let topic_shift = "Кстати, куда мы планируем поехать в отпуск в следующем месяце?";
        assert!(topic_shift.chars().count() >= SHORT_CONTINUITY_MAX_CHARS);
        assert_eq!(
            select_thread_to_join(topic_shift, &threads, now, 0.55),
            None
        );

        // Thread older than 10 minutes: short non-substantive (< 25 chars) still attaches to recent 24h thread
        let stale_threads = vec![ThreadCandidate {
            id: older_id,
            updated_at: now - Duration::hours(2),
            similarity: 0.15,
        }];
        assert_eq!(
            select_thread_to_join("да, спасибо!", &stale_threads, now, 0.55),
            Some(0)
        );

        // Thread older than 10 minutes: substantive (>= 25 chars) with low similarity spawns new thread
        let medium_shift = "Обсудим архитектуру нового сервиса";
        assert!(medium_shift.chars().count() >= SUBSTANTIVE_THREAD_MIN_CHARS);
        assert_eq!(
            select_thread_to_join(medium_shift, &stale_threads, now, 0.55),
            None
        );

        // No 24h threads at all -> always spawns first thread even for short greeting
        assert_eq!(select_thread_to_join("привет", &[], now, 0.55), None);
    }

    #[test]
    fn topic_title_prompt_enforces_language_matching() {
        assert!(TOPIC_TITLE_SYSTEM_PROMPT.contains("Russian"));
        assert!(TOPIC_TITLE_SYSTEM_PROMPT.contains("2 to 3"));
    }
}
