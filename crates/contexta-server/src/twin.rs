//! Digital twin configuration and push notification device token endpoints.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{NaiveTime, Utc};
use contexta_common::{TwinMode, TwinSettingsDto};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ai::traits::AiError;
use crate::ai::twin::generate_twin_decision_for_user;
use crate::auth::AuthUser;
use crate::chats;
use crate::error::ApiError;
use crate::state::AppState;

/// Maximum allowed auto-reply delay in seconds (1 hour).
pub const MAX_AUTO_REPLY_DELAY_SECS: u32 = 3600;

/// Request payload for `PUT /api/v1/twin/settings`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateTwinSettingsRequest {
    pub enabled: bool,
    pub mode: TwinMode,
    #[serde(default)]
    pub ghost_text_enabled: Option<bool>,
    #[serde(default)]
    pub auto_reply_when_offline: Option<bool>,
    pub persona_prompt: String,
    pub active_from: Option<String>,
    pub active_until: Option<String>,
    pub auto_reply_delay_secs: u32,
}

/// Request payload for `POST /api/v1/devices`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegisterDeviceRequest {
    pub platform: String,
    pub token: String,
}

/// Response payload for `POST /api/v1/devices`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct DeviceTokenResponse {
    pub id: Uuid,
    pub platform: String,
    pub token: String,
}

/// Request payload for `POST /api/v1/chats/{id}/twin/suggest`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SuggestTwinDraftRequest {
    #[serde(default)]
    pub draft_prefix: Option<String>,
}

/// Response payload for `POST /api/v1/chats/{id}/twin/suggest`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct SuggestTwinDraftResponse {
    pub suggestion: Option<String>,
    pub needs_owner: bool,
    pub handoff_reason: Option<String>,
}

/// Builds the `/api/v1/twin/settings`, `/api/v1/chats/{id}/twin/suggest`, and `/api/v1/devices` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/twin/settings",
            get(get_twin_settings).put(put_twin_settings),
        )
        .route("/api/v1/chats/{id}/twin/suggest", post(suggest_twin_draft))
        .route("/api/v1/devices", post(register_device))
}

/// Parses an optional `HH:MM` or `HH:MM:SS` wall-clock time string into a [`NaiveTime`].
pub fn parse_optional_time(raw: Option<&str>) -> Result<Option<NaiveTime>, ApiError> {
    let Some(value) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    NaiveTime::parse_from_str(value, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(value, "%H:%M:%S"))
        .map(Some)
        .map_err(|_| ApiError::validation("time must be in HH:MM or HH:MM:SS format"))
}

/// Formats a [`NaiveTime`] as `HH:MM`.
pub fn format_time(time: NaiveTime) -> String {
    time.format("%H:%M").to_string()
}

/// Converts [`TwinMode`] to its PostgreSQL enum string representation.
pub fn twin_mode_to_str(mode: TwinMode) -> &'static str {
    match mode {
        TwinMode::Off => "off",
        TwinMode::Suggest => "suggest",
        TwinMode::AutoReply => "auto_reply",
    }
}

/// Parses a PostgreSQL `twin_settings.mode` value into [`TwinMode`].
pub fn parse_twin_mode(raw: &str) -> Result<TwinMode, ApiError> {
    match raw {
        "off" => Ok(TwinMode::Off),
        "suggest" => Ok(TwinMode::Suggest),
        "auto_reply" => Ok(TwinMode::AutoReply),
        other => Err(ApiError::internal(format!("unknown twin mode: {other}"))),
    }
}

/// Validates and normalizes a push notification platform identifier.
pub fn validate_device_platform(raw: &str) -> Result<String, ApiError> {
    let normalized = raw.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "ios" | "android" | "web" | "desktop" => Ok(normalized),
        _ => Err(ApiError::validation(
            "platform must be one of: ios, android, web, desktop",
        )),
    }
}

async fn get_twin_settings(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<TwinSettingsDto>, ApiError> {
    let row = sqlx::query!(
        r#"
        SELECT
            enabled,
            mode,
            ghost_text_enabled,
            auto_reply_when_offline,
            persona_prompt,
            active_from,
            active_until,
            auto_reply_delay_secs,
            updated_at
        FROM twin_settings
        WHERE user_id = $1
        "#,
        auth.user_id
    )
    .fetch_optional(&state.db)
    .await?;

    let dto = match row {
        Some(r) => TwinSettingsDto {
            enabled: r.enabled,
            mode: parse_twin_mode(&r.mode)?,
            ghost_text_enabled: r.ghost_text_enabled,
            auto_reply_when_offline: r.auto_reply_when_offline,
            persona_prompt: r.persona_prompt,
            active_from: r.active_from.map(format_time),
            active_until: r.active_until.map(format_time),
            auto_reply_delay_secs: u32::try_from(r.auto_reply_delay_secs).unwrap_or(0),
            updated_at: r.updated_at,
        },
        None => TwinSettingsDto {
            enabled: false,
            mode: TwinMode::Suggest,
            ghost_text_enabled: true,
            auto_reply_when_offline: false,
            persona_prompt: String::new(),
            active_from: None,
            active_until: None,
            auto_reply_delay_secs: 30,
            updated_at: Utc::now(),
        },
    };

    Ok(Json(dto))
}

async fn put_twin_settings(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<UpdateTwinSettingsRequest>,
) -> Result<Json<TwinSettingsDto>, ApiError> {
    if payload.auto_reply_delay_secs > MAX_AUTO_REPLY_DELAY_SECS {
        return Err(ApiError::validation(format!(
            "auto_reply_delay_secs must be {MAX_AUTO_REPLY_DELAY_SECS} or less"
        )));
    }

    let active_from = parse_optional_time(payload.active_from.as_deref())?;
    let active_until = parse_optional_time(payload.active_until.as_deref())?;
    let mode_str = twin_mode_to_str(payload.mode);
    let ghost_text_enabled = payload.ghost_text_enabled.unwrap_or(matches!(
        payload.mode,
        TwinMode::Suggest | TwinMode::AutoReply
    ));
    let auto_reply_when_offline = payload
        .auto_reply_when_offline
        .unwrap_or(matches!(payload.mode, TwinMode::AutoReply));
    let persona_prompt = payload.persona_prompt.trim().to_owned();
    let delay_i32 = i32::try_from(payload.auto_reply_delay_secs).unwrap_or(30);

    let row = sqlx::query!(
        r#"
        INSERT INTO twin_settings (
            user_id,
            enabled,
            mode,
            ghost_text_enabled,
            auto_reply_when_offline,
            persona_prompt,
            active_from,
            active_until,
            auto_reply_delay_secs,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())
        ON CONFLICT (user_id)
        DO UPDATE SET
            enabled = EXCLUDED.enabled,
            mode = EXCLUDED.mode,
            ghost_text_enabled = EXCLUDED.ghost_text_enabled,
            auto_reply_when_offline = EXCLUDED.auto_reply_when_offline,
            persona_prompt = EXCLUDED.persona_prompt,
            active_from = EXCLUDED.active_from,
            active_until = EXCLUDED.active_until,
            auto_reply_delay_secs = EXCLUDED.auto_reply_delay_secs,
            updated_at = NOW()
        RETURNING
            enabled,
            mode,
            ghost_text_enabled,
            auto_reply_when_offline,
            persona_prompt,
            active_from,
            active_until,
            auto_reply_delay_secs,
            updated_at
        "#,
        auth.user_id,
        payload.enabled,
        mode_str,
        ghost_text_enabled,
        auto_reply_when_offline,
        persona_prompt,
        active_from,
        active_until,
        delay_i32
    )
    .fetch_one(&state.db)
    .await?;

    Ok(Json(TwinSettingsDto {
        enabled: row.enabled,
        mode: parse_twin_mode(&row.mode)?,
        ghost_text_enabled: row.ghost_text_enabled,
        auto_reply_when_offline: row.auto_reply_when_offline,
        persona_prompt: row.persona_prompt,
        active_from: row.active_from.map(format_time),
        active_until: row.active_until.map(format_time),
        auto_reply_delay_secs: u32::try_from(row.auto_reply_delay_secs).unwrap_or(0),
        updated_at: row.updated_at,
    }))
}

async fn suggest_twin_draft(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(chat_id): Path<Uuid>,
    payload: Option<Json<SuggestTwinDraftRequest>>,
) -> Result<Json<SuggestTwinDraftResponse>, ApiError> {
    let _ = chats::ensure_chat_member(&state.db, chat_id, auth.user_id).await?;

    let draft_prefix = payload
        .and_then(|Json(p)| p.draft_prefix)
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());

    let persona_prompt = sqlx::query!(
        r#"
        SELECT persona_prompt
        FROM twin_settings
        WHERE user_id = $1
        "#,
        auth.user_id
    )
    .fetch_optional(&state.db)
    .await?
    .map(|r| r.persona_prompt)
    .unwrap_or_default();

    let latest_peer_msg = sqlx::query!(
        r#"
        SELECT sender_id, COALESCE(text, transcript) AS content
        FROM messages
        WHERE chat_id = $1
          AND sender_id <> $2
          AND deleted_at IS NULL
          AND (text IS NOT NULL OR transcript IS NOT NULL)
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        chat_id,
        auth.user_id
    )
    .fetch_optional(&state.db)
    .await?;

    let (peer_user_id, latest_incoming_text) = match latest_peer_msg {
        Some(row) => (Some(row.sender_id), row.content),
        None => {
            let fallback_peer = sqlx::query!(
                r#"
                SELECT user_id
                FROM chat_members
                WHERE chat_id = $1 AND user_id <> $2
                LIMIT 1
                "#,
                chat_id,
                auth.user_id
            )
            .fetch_optional(&state.db)
            .await?
            .map(|r| r.user_id);
            (fallback_peer, None)
        }
    };

    match generate_twin_decision_for_user(
        &state,
        chat_id,
        auth.user_id,
        peer_user_id,
        &persona_prompt,
        latest_incoming_text.as_deref(),
        draft_prefix.as_deref(),
    )
    .await
    {
        Ok(decision) => Ok(Json(SuggestTwinDraftResponse {
            suggestion: if decision.should_reply {
                decision.reply
            } else {
                None
            },
            needs_owner: decision.needs_owner,
            handoff_reason: decision.handoff_reason,
        })),
        Err(AiError::Disabled) => Ok(Json(SuggestTwinDraftResponse {
            suggestion: None,
            needs_owner: false,
            handoff_reason: None,
        })),
        Err(err) => {
            tracing::warn!(%chat_id, user_id = %auth.user_id, error = %err, "on-demand twin suggestion failed");
            Ok(Json(SuggestTwinDraftResponse {
                suggestion: None,
                needs_owner: false,
                handoff_reason: None,
            }))
        }
    }
}

async fn register_device(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<RegisterDeviceRequest>,
) -> Result<Json<DeviceTokenResponse>, ApiError> {
    let platform = validate_device_platform(&payload.platform)?;
    let token = payload.token.trim().to_owned();
    if token.is_empty() {
        return Err(ApiError::validation("device token cannot be empty"));
    }

    let row = sqlx::query!(
        r#"
        INSERT INTO device_tokens (user_id, platform, token)
        VALUES ($1, $2, $3)
        ON CONFLICT (token)
        DO UPDATE SET
            user_id = EXCLUDED.user_id,
            platform = EXCLUDED.platform,
            updated_at = NOW()
        RETURNING id, platform, token
        "#,
        auth.user_id,
        platform,
        token
    )
    .fetch_one(&state.db)
    .await?;

    Ok(Json(DeviceTokenResponse {
        id: row.id,
        platform: row.platform,
        token: row.token,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_optional_wall_clock_times() {
        assert_eq!(
            parse_optional_time(Some("09:30")).expect("valid HH:MM"),
            Some(NaiveTime::from_hms_opt(9, 30, 0).unwrap())
        );
        assert_eq!(
            parse_optional_time(Some("18:45:10")).expect("valid HH:MM:SS"),
            Some(NaiveTime::from_hms_opt(18, 45, 10).unwrap())
        );
        assert_eq!(parse_optional_time(Some("   ")).expect("blank"), None);
        assert_eq!(parse_optional_time(None).expect("none"), None);
        assert!(parse_optional_time(Some("25:00")).is_err());
    }

    #[test]
    fn validates_device_platforms_and_twin_modes() {
        assert_eq!(validate_device_platform("iOS").expect("ios"), "ios");
        assert_eq!(
            validate_device_platform("ANDROID").expect("android"),
            "android"
        );
        assert!(validate_device_platform("blackberry").is_err());

        for mode in [TwinMode::Off, TwinMode::Suggest, TwinMode::AutoReply] {
            let s = twin_mode_to_str(mode);
            assert_eq!(parse_twin_mode(s).expect("parse mode"), mode);
        }
    }

    #[test]
    fn suggest_twin_draft_dto_roundtrips_json() {
        let req: SuggestTwinDraftRequest =
            serde_json::from_str(r#"{"draft_prefix":"Буду в офисе"}"#).expect("parse req");
        assert_eq!(req.draft_prefix.as_deref(), Some("Буду в офисе"));

        let empty_req: SuggestTwinDraftRequest =
            serde_json::from_str(r#"{}"#).expect("parse empty req");
        assert!(empty_req.draft_prefix.is_none());

        let resp = SuggestTwinDraftResponse {
            suggestion: Some("Буду в офисе во вторник в 11:00".to_owned()),
            needs_owner: false,
            handoff_reason: None,
        };
        let json = serde_json::to_string(&resp).expect("serialize resp");
        let decoded: SuggestTwinDraftResponse =
            serde_json::from_str(&json).expect("deserialize resp");
        assert_eq!(decoded, resp);
    }
}
