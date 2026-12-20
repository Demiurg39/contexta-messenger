//! Contact management, user blocking, and fraud alert dismissal endpoints.

use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
pub use contexta_common::ContactDto;
use contexta_common::{FraudAlertDto, FraudSeverity};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;
use crate::users;

/// Request payload for `POST /api/v1/contacts`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AddContactRequest {
    pub contact_user_id: Uuid,
    pub nickname: Option<String>,
}

/// Response payload for `POST /api/v1/users/{id}/block`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct BlockUserResponse {
    pub user_id: Uuid,
    pub blocked: bool,
}

/// Response payload for `POST /api/v1/fraud-alerts/{id}/dismiss`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct DismissFraudAlertResponse {
    pub alert_id: Uuid,
    pub dismissed: bool,
}

/// Query parameters for `GET /api/v1/fraud-alerts`.
#[derive(Debug, Clone, Deserialize)]
pub struct ListFraudAlertsQuery {
    pub chat_id: Option<Uuid>,
    pub include_dismissed: Option<bool>,
}

/// Builds the contacts and safety sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/contacts", get(list_contacts).post(add_contact))
        .route(
            "/api/v1/users/{id}/block",
            post(block_user).delete(unblock_user),
        )
        .route("/api/v1/fraud-alerts", get(list_fraud_alerts))
        .route(
            "/api/v1/chats/{id}/fraud-alerts",
            get(list_chat_fraud_alerts),
        )
        .route(
            "/api/v1/fraud-alerts/{id}/dismiss",
            post(dismiss_fraud_alert),
        )
}

async fn list_contacts(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<ContactDto>>, ApiError> {
    let rows = sqlx::query!(
        r#"
        SELECT contact_user_id, nickname, is_blocked
        FROM contacts
        WHERE owner_id = $1
        ORDER BY created_at DESC
        "#,
        auth.user_id
    )
    .fetch_all(&state.db)
    .await?;

    let mut contacts = Vec::with_capacity(rows.len());
    for row in rows {
        let profile = users::fetch_user_profile(&state.db, &state.ws, row.contact_user_id).await?;
        contacts.push(ContactDto {
            contact_user_id: row.contact_user_id,
            nickname: row.nickname,
            is_blocked: row.is_blocked,
            profile,
        });
    }

    Ok(Json(contacts))
}

async fn add_contact(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<AddContactRequest>,
) -> Result<Json<ContactDto>, ApiError> {
    if payload.contact_user_id == auth.user_id {
        return Err(ApiError::validation("cannot add yourself as a contact"));
    }

    let profile = users::fetch_user_profile(&state.db, &state.ws, payload.contact_user_id).await?;
    let nickname = payload
        .nickname
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty());

    let row = sqlx::query!(
        r#"
        INSERT INTO contacts (owner_id, contact_user_id, nickname)
        VALUES ($1, $2, $3)
        ON CONFLICT (owner_id, contact_user_id)
        DO UPDATE SET nickname = COALESCE(EXCLUDED.nickname, contacts.nickname)
        RETURNING nickname, is_blocked
        "#,
        auth.user_id,
        payload.contact_user_id,
        nickname
    )
    .fetch_one(&state.db)
    .await?;

    Ok(Json(ContactDto {
        contact_user_id: payload.contact_user_id,
        nickname: row.nickname,
        is_blocked: row.is_blocked,
        profile,
    }))
}

async fn block_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(target_user_id): Path<Uuid>,
) -> Result<Json<BlockUserResponse>, ApiError> {
    if target_user_id == auth.user_id {
        return Err(ApiError::validation("cannot block yourself"));
    }

    let exists = sqlx::query!(
        r#"
        SELECT id
        FROM users
        WHERE id = $1
        "#,
        target_user_id
    )
    .fetch_optional(&state.db)
    .await?;

    if exists.is_none() {
        return Err(ApiError::not_found("user not found"));
    }

    let mut tx = state.db.begin().await?;
    sqlx::query!(
        r#"
        INSERT INTO blocked_users (blocker_id, blocked_id)
        VALUES ($1, $2)
        ON CONFLICT (blocker_id, blocked_id) DO NOTHING
        "#,
        auth.user_id,
        target_user_id
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query!(
        r#"
        UPDATE contacts
        SET is_blocked = TRUE
        WHERE owner_id = $1 AND contact_user_id = $2
        "#,
        auth.user_id,
        target_user_id
    )
    .execute(&mut *tx)
    .await?;

    // Automatically dismiss active fraud alerts in direct chats with the blocked user.
    sqlx::query!(
        r#"
        UPDATE fraud_alerts fa
        SET is_dismissed = TRUE
        WHERE fa.user_id = $1
          AND fa.is_dismissed = FALSE
          AND fa.chat_id IN (
              SELECT c.id
              FROM chats c
              INNER JOIN chat_members cm1 ON cm1.chat_id = c.id AND cm1.user_id = $1
              INNER JOIN chat_members cm2 ON cm2.chat_id = c.id AND cm2.user_id = $2
              WHERE c.kind = 'direct'
          )
        "#,
        auth.user_id,
        target_user_id
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Json(BlockUserResponse {
        user_id: target_user_id,
        blocked: true,
    }))
}

async fn unblock_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(target_user_id): Path<Uuid>,
) -> Result<Json<BlockUserResponse>, ApiError> {
    if target_user_id == auth.user_id {
        return Err(ApiError::validation("cannot unblock yourself"));
    }

    let mut tx = state.db.begin().await?;
    sqlx::query!(
        r#"
        DELETE FROM blocked_users
        WHERE blocker_id = $1 AND blocked_id = $2
        "#,
        auth.user_id,
        target_user_id
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query!(
        r#"
        UPDATE contacts
        SET is_blocked = FALSE
        WHERE owner_id = $1 AND contact_user_id = $2
        "#,
        auth.user_id,
        target_user_id
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Json(BlockUserResponse {
        user_id: target_user_id,
        blocked: false,
    }))
}

fn parse_fraud_severity(raw: &str) -> FraudSeverity {
    match raw.trim().to_ascii_lowercase().as_str() {
        "low" => FraudSeverity::Low,
        "medium" => FraudSeverity::Medium,
        "critical" => FraudSeverity::Critical,
        _ => FraudSeverity::High,
    }
}

async fn list_fraud_alerts(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<ListFraudAlertsQuery>,
) -> Result<Json<Vec<FraudAlertDto>>, ApiError> {
    let include_dismissed = query.include_dismissed.unwrap_or(false);
    let rows = sqlx::query!(
        r#"
        SELECT
            id,
            chat_id,
            message_id,
            severity,
            category,
            reason,
            confidence,
            is_dismissed,
            created_at
        FROM fraud_alerts
        WHERE user_id = $1
          AND ($2::uuid IS NULL OR chat_id = $2)
          AND ($3::bool OR is_dismissed = FALSE)
        ORDER BY created_at DESC
        LIMIT 50
        "#,
        auth.user_id,
        query.chat_id,
        include_dismissed
    )
    .fetch_all(&state.db)
    .await?;

    let alerts = rows
        .into_iter()
        .map(|row| FraudAlertDto {
            id: row.id,
            chat_id: row.chat_id,
            message_id: row.message_id,
            severity: parse_fraud_severity(&row.severity),
            category: row.category,
            reason: row.reason,
            confidence: row.confidence,
            is_dismissed: row.is_dismissed,
            created_at: row.created_at,
        })
        .collect();

    Ok(Json(alerts))
}

async fn list_chat_fraud_alerts(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
) -> Result<Json<Vec<FraudAlertDto>>, ApiError> {
    list_fraud_alerts(
        State(state),
        auth,
        Query(ListFraudAlertsQuery {
            chat_id: Some(chat_id),
            include_dismissed: Some(false),
        }),
    )
    .await
}

async fn dismiss_fraud_alert(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(alert_id): Path<Uuid>,
) -> Result<Json<DismissFraudAlertResponse>, ApiError> {
    let result = sqlx::query!(
        r#"
        UPDATE fraud_alerts
        SET is_dismissed = TRUE, dismissed_at = NOW()
        WHERE id = $1 AND user_id = $2
        "#,
        alert_id,
        auth.user_id
    )
    .execute(&state.db)
    .await?;

    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("fraud alert not found"));
    }

    Ok(Json(DismissFraudAlertResponse {
        alert_id,
        dismissed: true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_fraud_severity_maps_known_levels_and_defaults_to_high() {
        assert_eq!(parse_fraud_severity("low"), FraudSeverity::Low);
        assert_eq!(parse_fraud_severity("MEDIUM"), FraudSeverity::Medium);
        assert_eq!(parse_fraud_severity("high"), FraudSeverity::High);
        assert_eq!(parse_fraud_severity(" critical "), FraudSeverity::Critical);
        assert_eq!(parse_fraud_severity("unknown"), FraudSeverity::High);
    }
}
