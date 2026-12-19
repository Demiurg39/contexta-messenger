//! Implicit Digital Twin feedback recording and periodic style reflection trigger.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use contexta_common::TwinFeedbackOutcome;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ai::worker::AiJob;
use crate::auth::AuthUser;
use crate::chats;
use crate::error::ApiError;
use crate::state::AppState;

/// Number of new feedback rows per user between automatic background style-reflection passes.
pub const STYLE_REFLECTION_CADENCE: i64 = 10;

/// Request payload for `POST /api/v1/twin/feedback`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RecordTwinFeedbackRequest {
    pub chat_id: Uuid,
    pub suggested_text: String,
    #[serde(default)]
    pub actual_text: Option<String>,
    pub outcome: TwinFeedbackOutcome,
}

/// Response payload for `POST /api/v1/twin/feedback`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct TwinFeedbackResponse {
    pub id: Uuid,
    pub outcome: TwinFeedbackOutcome,
    pub total_feedback_count: i64,
    pub reflection_triggered: bool,
}

/// Returns `true` when `total_feedback_count` hits the style-reflection cadence boundary.
pub fn should_trigger_style_reflection(total_feedback_count: i64) -> bool {
    total_feedback_count > 0 && total_feedback_count % STYLE_REFLECTION_CADENCE == 0
}

/// Builds the `/api/v1/twin/feedback` sub-router.
pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/twin/feedback", post(record_twin_feedback))
}

async fn record_twin_feedback(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<RecordTwinFeedbackRequest>,
) -> Result<(StatusCode, Json<TwinFeedbackResponse>), ApiError> {
    let suggested = payload.suggested_text.trim().to_owned();
    if suggested.is_empty() {
        return Err(ApiError::validation("suggested_text cannot be empty"));
    }

    // Verify caller belongs to the target chat.
    let _ = chats::ensure_chat_member(&state.db, payload.chat_id, auth.user_id).await?;

    let actual = payload
        .actual_text
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty());
    let outcome_str = payload.outcome.as_str();

    let inserted = sqlx::query!(
        r#"
        INSERT INTO twin_feedback (user_id, chat_id, suggested_text, actual_text, outcome)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
        auth.user_id,
        payload.chat_id,
        suggested,
        actual,
        outcome_str
    )
    .fetch_one(&state.db)
    .await?;

    let count_row = sqlx::query!(
        r#"
        SELECT COUNT(*)::bigint AS "count!"
        FROM twin_feedback
        WHERE user_id = $1
        "#,
        auth.user_id
    )
    .fetch_one(&state.db)
    .await?;

    let reflection_triggered = should_trigger_style_reflection(count_row.count);
    if reflection_triggered {
        state.enqueue_ai_job(AiJob::ReflectTwinStyle {
            user_id: auth.user_id,
        });
    }

    Ok((
        StatusCode::CREATED,
        Json(TwinFeedbackResponse {
            id: inserted.id,
            outcome: payload.outcome,
            total_feedback_count: count_row.count,
            reflection_triggered,
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_reflection_triggers_strictly_every_ten_entries() {
        assert!(!should_trigger_style_reflection(0));
        assert!(!should_trigger_style_reflection(1));
        assert!(!should_trigger_style_reflection(9));
        assert!(should_trigger_style_reflection(10));
        assert!(!should_trigger_style_reflection(11));
        assert!(should_trigger_style_reflection(20));
        assert!(should_trigger_style_reflection(30));
    }
}
