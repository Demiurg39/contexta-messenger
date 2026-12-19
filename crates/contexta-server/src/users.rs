//! User profile management and lookup endpoints.

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use contexta_common::{UserGender, UserProfile};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;
use crate::ws::WsHub;

/// Minimum length of a valid Contexta `@username` (without the leading `@`).
pub const MIN_USERNAME_LEN: usize = 3;

/// Maximum length of a valid Contexta `@username` (without the leading `@`).
pub const MAX_USERNAME_LEN: usize = 32;

/// Request payload for `POST /api/v1/auth/complete-profile`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CompleteProfileRequest {
    pub first_name: String,
    pub last_name: Option<String>,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    pub birthday: Option<String>,
    #[serde(default)]
    pub gender: Option<UserGender>,
}

/// Request payload for `PATCH /api/v1/users/me`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateProfileRequest {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    pub birthday: Option<String>,
    #[serde(default)]
    pub gender: Option<UserGender>,
}

/// Query string for `GET /api/v1/users/lookup?q=...`.
#[derive(Debug, Clone, Deserialize)]
pub struct LookupQuery {
    pub q: String,
}

/// Normalizes and validates a username (strips optional leading `@`, lowercases, enforces
/// `[a-z][a-z0-9_]{2,31}`).
pub fn normalize_and_validate_username(raw: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix('@').unwrap_or(trimmed);
    let normalized = stripped.to_ascii_lowercase();

    if normalized.len() < MIN_USERNAME_LEN || normalized.len() > MAX_USERNAME_LEN {
        return Err(ApiError::validation(format!(
            "username must be between {MIN_USERNAME_LEN} and {MAX_USERNAME_LEN} characters"
        )));
    }

    let bytes = normalized.as_bytes();
    if !bytes[0].is_ascii_lowercase() {
        return Err(ApiError::validation(
            "username must start with an ASCII letter",
        ));
    }

    if !bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
    {
        return Err(ApiError::validation(
            "username may only contain ASCII letters, digits, and underscores",
        ));
    }

    Ok(normalized)
}

/// Parses a birthday string in `YYYY-MM-DD`, `DD.MM.YYYY`, or `YYYY.MM.DD` format into a [`NaiveDate`].
pub fn parse_birthday(raw: &str) -> Result<NaiveDate, ApiError> {
    let trimmed = raw.trim();
    for fmt in ["%Y-%m-%d", "%d.%m.%Y", "%Y.%m.%d", "%d/%m/%Y"] {
        if let Ok(date) = NaiveDate::parse_from_str(trimmed, fmt) {
            return Ok(date);
        }
    }
    Err(ApiError::validation(
        "birthday must be in DD.MM.YYYY or YYYY-MM-DD format",
    ))
}

/// Builds a combined `display_name` from `first_name` and optional `last_name`.
pub fn format_display_name(first_name: &str, last_name: Option<&str>) -> String {
    match last_name.map(str::trim).filter(|s| !s.is_empty()) {
        Some(last) => format!("{first_name} {last}"),
        None => first_name.to_owned(),
    }
}

/// Fetches a [`UserProfile`] by `user_id`, enriching online state from [`WsHub`].
pub async fn fetch_user_profile(
    db: &PgPool,
    ws: &WsHub,
    user_id: Uuid,
) -> Result<UserProfile, ApiError> {
    let row = sqlx::query!(
        r#"
        SELECT
            id,
            phone,
            first_name,
            last_name,
            display_name,
            username,
            bio,
            birthday,
            avatar_url,
            gender,
            is_profile_complete,
            last_seen_at
        FROM users
        WHERE id = $1
        "#,
        user_id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::not_found("user not found"))?;

    let is_online = ws.is_user_online(row.id).await;

    Ok(UserProfile {
        id: row.id,
        phone: row.phone,
        first_name: row.first_name,
        last_name: row.last_name,
        display_name: row.display_name,
        username: row.username,
        bio: row.bio,
        birthday: row.birthday.map(|d| d.format("%Y-%m-%d").to_string()),
        avatar_url: row.avatar_url,
        gender: UserGender::from_str_lossy(&row.gender),
        is_profile_complete: row.is_profile_complete,
        is_online,
        last_seen_at: row.last_seen_at,
    })
}

/// Applies onboarding profile completion (`POST /api/v1/auth/complete-profile`).
pub async fn apply_complete_profile(
    state: &AppState,
    user_id: Uuid,
    payload: CompleteProfileRequest,
) -> Result<UserProfile, ApiError> {
    let first_name = payload.first_name.trim().to_owned();
    if first_name.is_empty() {
        return Err(ApiError::validation("first_name is required"));
    }

    let last_name = payload
        .last_name
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());

    let username = match payload
        .username
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
    {
        Some(raw) => Some(normalize_and_validate_username(&raw)?),
        None => None,
    };

    let birthday = match payload
        .birthday
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
    {
        Some(raw) => Some(parse_birthday(&raw)?),
        None => None,
    };

    let bio = payload
        .bio
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());
    let avatar_url = payload
        .avatar_url
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());

    if let Some(ref uname) = username {
        ensure_username_available(&state.db, uname, user_id).await?;
    }

    let gender = payload.gender.map(|g| g.as_str().to_owned());
    let display_name = format_display_name(&first_name, last_name.as_deref());

    sqlx::query!(
        r#"
        UPDATE users
        SET
            first_name = $2,
            last_name = $3,
            display_name = $4,
            username = COALESCE($5, username),
            bio = COALESCE($6, bio),
            birthday = COALESCE($7, birthday),
            avatar_url = COALESCE($8, avatar_url),
            gender = COALESCE($9, gender),
            is_profile_complete = TRUE,
            updated_at = NOW()
        WHERE id = $1
        "#,
        user_id,
        first_name,
        last_name,
        display_name,
        username,
        bio,
        birthday,
        avatar_url,
        gender
    )
    .execute(&state.db)
    .await?;

    fetch_user_profile(&state.db, &state.ws, user_id).await
}

async fn ensure_username_available(
    db: &PgPool,
    username: &str,
    self_user_id: Uuid,
) -> Result<(), ApiError> {
    let taken = sqlx::query!(
        r#"
        SELECT id
        FROM users
        WHERE LOWER(username) = $1 AND id <> $2
        "#,
        username,
        self_user_id
    )
    .fetch_optional(db)
    .await?;

    if taken.is_some() {
        return Err(ApiError::conflict("username is already taken"));
    }
    Ok(())
}

/// Builds the `/api/v1/users` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/users/me", get(get_me).patch(patch_me))
        .route("/api/v1/users/lookup", get(lookup_user))
}

async fn get_me(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<UserProfile>, ApiError> {
    let profile = fetch_user_profile(&state.db, &state.ws, auth.user_id).await?;
    Ok(Json(profile))
}

async fn patch_me(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<UpdateProfileRequest>,
) -> Result<Json<UserProfile>, ApiError> {
    let current = sqlx::query!(
        r#"
        SELECT first_name, last_name, username, bio, birthday, avatar_url, gender
        FROM users
        WHERE id = $1
        "#,
        auth.user_id
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("user not found"))?;

    let first_name = match payload.first_name {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                return Err(ApiError::validation("first_name cannot be blank"));
            }
            Some(trimmed)
        }
        None => current.first_name,
    };

    let last_name = match payload.last_name {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        None => current.last_name,
    };

    let username = match payload.username {
        Some(raw) => {
            let normalized = normalize_and_validate_username(&raw)?;
            ensure_username_available(&state.db, &normalized, auth.user_id).await?;
            Some(normalized)
        }
        None => current.username,
    };

    let birthday = match payload.birthday {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(parse_birthday(trimmed)?)
            }
        }
        None => current.birthday,
    };

    let bio = match payload.bio {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        None => current.bio,
    };

    let avatar_url = match payload.avatar_url {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        None => current.avatar_url,
    };

    let gender = payload
        .gender
        .map(|g| g.as_str().to_owned())
        .unwrap_or(current.gender);

    let display_name = first_name
        .as_deref()
        .map(|first| format_display_name(first, last_name.as_deref()));

    sqlx::query!(
        r#"
        UPDATE users
        SET
            first_name = $2,
            last_name = $3,
            display_name = $4,
            username = $5,
            bio = $6,
            birthday = $7,
            avatar_url = $8,
            gender = $9,
            updated_at = NOW()
        WHERE id = $1
        "#,
        auth.user_id,
        first_name,
        last_name,
        display_name,
        username,
        bio,
        birthday,
        avatar_url,
        gender
    )
    .execute(&state.db)
    .await?;

    let profile = fetch_user_profile(&state.db, &state.ws, auth.user_id).await?;
    Ok(Json(profile))
}

/// Updates `users.last_seen_at` to the current UTC timestamp and returns it.
/// Errors are logged and ignored so presence bookkeeping never breaks request handling.
pub async fn touch_last_seen(db: &PgPool, user_id: Uuid) -> DateTime<Utc> {
    let now = Utc::now();
    if let Err(err) = sqlx::query!(
        r#"
        UPDATE users
        SET last_seen_at = $2
        WHERE id = $1
        "#,
        user_id,
        now
    )
    .execute(db)
    .await
    {
        tracing::warn!(%user_id, error = %err, "failed updating user last_seen_at");
    }
    now
}

async fn lookup_user(
    State(state): State<AppState>,
    _auth: AuthUser,
    Query(query): Query<LookupQuery>,
) -> Result<Json<UserProfile>, ApiError> {
    let trimmed = query.q.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation("query parameter q cannot be empty"));
    }

    let normalized_username = trimmed
        .strip_prefix('@')
        .unwrap_or(trimmed)
        .to_ascii_lowercase();

    let found = sqlx::query!(
        r#"
        SELECT id
        FROM users
        WHERE phone = $1 OR LOWER(username) = $2
        LIMIT 1
        "#,
        trimmed,
        normalized_username
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("user not found"))?;

    let profile = fetch_user_profile(&state.db, &state.ws, found.id).await?;
    Ok(Json(profile))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_validation_normalizes_valid_inputs() {
        assert_eq!(
            normalize_and_validate_username("@Alice_01").expect("valid"),
            "alice_01"
        );
        assert_eq!(
            normalize_and_validate_username("  bob_dev  ").expect("valid"),
            "bob_dev"
        );
        assert_eq!(
            normalize_and_validate_username("abc").expect("min len"),
            "abc"
        );
    }

    #[test]
    fn username_validation_rejects_invalid_inputs() {
        for bad in [
            "",
            "@",
            "ab",
            "1alice",
            "_alice",
            "alice-dev",
            "alice.dev",
            "alice dev",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", // 33 chars
        ] {
            assert!(
                normalize_and_validate_username(bad).is_err(),
                "expected invalid username for {bad:?}"
            );
        }
    }

    #[test]
    fn birthday_parsing_and_display_name_formatting() {
        assert_eq!(
            parse_birthday("1995-04-12").expect("valid ISO date"),
            NaiveDate::from_ymd_opt(1995, 4, 12).unwrap()
        );
        assert_eq!(
            parse_birthday("05.08.2007").expect("valid DD.MM.YYYY date"),
            NaiveDate::from_ymd_opt(2007, 8, 5).unwrap()
        );
        assert_eq!(
            parse_birthday("2007.08.05").expect("valid YYYY.MM.DD date"),
            NaiveDate::from_ymd_opt(2007, 8, 5).unwrap()
        );
        assert!(parse_birthday("12-04-1995").is_err());
        assert!(parse_birthday("2026-02-30").is_err());

        assert_eq!(format_display_name("Alice", Some("Mercer")), "Alice Mercer");
        assert_eq!(format_display_name("Alice", Some("   ")), "Alice");
        assert_eq!(format_display_name("Alice", None), "Alice");
    }
}
