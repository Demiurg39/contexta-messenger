//! JWT authentication, Axum `AuthUser` extractor, and OTP auth endpoints.

use axum::extract::{FromRequestParts, State};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::routing::post;
use axum::{Json, Router};
use chrono::{Duration, Utc};
use contexta_common::UserProfile;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::config::JwtConfig;
use crate::error::ApiError;
use crate::sms::{
    generate_otp_code, is_valid_e164_phone, is_valid_otp_format, OTP_MAX_ATTEMPTS, OTP_TTL_SECS,
};
use crate::state::AppState;
use crate::users::{self, CompleteProfileRequest};

/// JWT claims encoded into access tokens.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claims {
    /// Subject: authenticated user UUID.
    pub sub: String,
    /// Issued-at UNIX timestamp (seconds).
    pub iat: usize,
    /// Expiration UNIX timestamp (seconds).
    pub exp: usize,
}

/// Authenticated user extracted from `Authorization: Bearer <token>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthUser {
    pub user_id: Uuid,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| ApiError::unauthorized("missing Authorization header"))?;

        let token = extract_bearer_token(header)
            .ok_or_else(|| ApiError::unauthorized("invalid Authorization header format"))?;

        let user_id = verify_jwt(token, &state.jwt)?;
        Ok(Self { user_id })
    }
}

/// Extracts the token portion from a `Bearer <token>` header value.
pub fn extract_bearer_token(header: &str) -> Option<&str> {
    let trimmed = header.trim();
    let token = trimmed.strip_prefix("Bearer ")?.trim();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

/// Issues a signed HS256 JWT access token for `user_id`.
pub fn issue_jwt(user_id: Uuid, jwt: &JwtConfig) -> Result<String, ApiError> {
    let now = Utc::now().timestamp();
    let exp = now + jwt.ttl_secs;
    let claims = Claims {
        sub: user_id.to_string(),
        iat: usize::try_from(now).unwrap_or(0),
        exp: usize::try_from(exp).unwrap_or(0),
    };

    let encoding_key = EncodingKey::from_secret(jwt.secret.as_bytes())
        .map_err(|err| ApiError::internal(format!("invalid JWT encoding key: {err}")))?;

    jsonwebtoken::encode(&Header::new(Algorithm::HS256), &claims, &encoding_key)
        .map_err(|err| ApiError::internal(format!("failed to issue JWT: {err}")))
}

/// Verifies an HS256 JWT access token and returns the authenticated user's [`Uuid`].
pub fn verify_jwt(token: &str, jwt: &JwtConfig) -> Result<Uuid, ApiError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    validation.leeway = 0;

    let decoding_key = DecodingKey::from_secret(jwt.secret.as_bytes())
        .map_err(|err| ApiError::internal(format!("invalid JWT decoding key: {err}")))?;

    let decoded = jsonwebtoken::decode::<Claims>(token, &decoding_key, &validation)
        .map_err(|_| ApiError::unauthorized("invalid or expired token"))?;

    Uuid::parse_str(&decoded.claims.sub)
        .map_err(|_| ApiError::unauthorized("malformed subject claim"))
}

/// Computes a hex-encoded SHA-256 hash scoped to `(phone, code)` for storage in `otp_codes`.
pub fn hash_otp_code(phone: &str, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(phone.as_bytes());
    hasher.update(b":");
    hasher.update(code.as_bytes());
    hex::encode(hasher.finalize())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&a, &b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

/// Request payload for `POST /api/v1/auth/request-otp`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RequestOtpRequest {
    pub phone: String,
}

/// Response payload for `POST /api/v1/auth/request-otp`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct RequestOtpResponse {
    pub status: String,
}

/// Request payload for `POST /api/v1/auth/verify-otp`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VerifyOtpRequest {
    pub phone: String,
    pub code: String,
}

/// Response payload for `POST /api/v1/auth/verify-otp`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct VerifyOtpResponse {
    pub token: String,
    pub is_new_user: bool,
    pub profile: UserProfile,
}

/// Builds the `/api/v1/auth` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/request-otp", post(request_otp))
        .route("/api/v1/auth/verify-otp", post(verify_otp))
        .route("/api/v1/auth/complete-profile", post(complete_profile))
}

async fn request_otp(
    State(state): State<AppState>,
    Json(payload): Json<RequestOtpRequest>,
) -> Result<Json<RequestOtpResponse>, ApiError> {
    let phone = payload.phone.trim();
    if !is_valid_e164_phone(phone) {
        return Err(ApiError::validation(
            "phone must be a valid E.164 number (e.g. +15550101234)",
        ));
    }

    let code = generate_otp_code();
    let code_hash = hash_otp_code(phone, &code);
    let expires_at = Utc::now() + Duration::seconds(OTP_TTL_SECS);

    sqlx::query!(
        r#"
        INSERT INTO otp_codes (phone, code_hash, expires_at)
        VALUES ($1, $2, $3)
        "#,
        phone,
        code_hash,
        expires_at
    )
    .execute(&state.db)
    .await?;

    state.sms.send_otp(phone, &code).await?;

    Ok(Json(RequestOtpResponse {
        status: "sent".to_owned(),
    }))
}

async fn verify_otp(
    State(state): State<AppState>,
    Json(payload): Json<VerifyOtpRequest>,
) -> Result<Json<VerifyOtpResponse>, ApiError> {
    let phone = payload.phone.trim();
    if !is_valid_e164_phone(phone) {
        return Err(ApiError::validation(
            "phone must be a valid E.164 number (e.g. +15550101234)",
        ));
    }
    let code = payload.code.trim();
    if !is_valid_otp_format(code) {
        return Err(ApiError::validation("OTP code must be 6 ASCII digits"));
    }

    let record = sqlx::query!(
        r#"
        SELECT id, code_hash, expires_at, attempts, consumed_at
        FROM otp_codes
        WHERE phone = $1
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        phone
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::unauthorized("no OTP code found for phone"))?;

    let now = Utc::now();
    if record.consumed_at.is_some() {
        return Err(ApiError::unauthorized("OTP code has already been used"));
    }
    if now >= record.expires_at {
        return Err(ApiError::unauthorized("OTP code has expired"));
    }
    if record.attempts >= i32::try_from(OTP_MAX_ATTEMPTS).unwrap_or(5) {
        return Err(ApiError::rate_limited(
            "maximum OTP verification attempts exceeded",
        ));
    }

    let candidate_hash = hash_otp_code(phone, code);
    if !constant_time_eq(record.code_hash.as_bytes(), candidate_hash.as_bytes()) {
        sqlx::query!(
            r#"
            UPDATE otp_codes
            SET attempts = attempts + 1
            WHERE id = $1
            "#,
            record.id
        )
        .execute(&state.db)
        .await?;
        return Err(ApiError::unauthorized("invalid OTP code"));
    }

    let consumed = sqlx::query!(
        r#"
        UPDATE otp_codes
        SET consumed_at = $2
        WHERE id = $1 AND consumed_at IS NULL
        "#,
        record.id,
        now
    )
    .execute(&state.db)
    .await?;

    if consumed.rows_affected() != 1 {
        return Err(ApiError::unauthorized("OTP code has already been used"));
    }

    let existing = sqlx::query!(
        r#"
        SELECT id
        FROM users
        WHERE phone = $1
        "#,
        phone
    )
    .fetch_optional(&state.db)
    .await?;

    let (user_id, is_new_user) = match existing {
        Some(row) => (row.id, false),
        None => {
            let inserted = sqlx::query!(
                r#"
                INSERT INTO users (phone)
                VALUES ($1)
                RETURNING id
                "#,
                phone
            )
            .fetch_one(&state.db)
            .await?;
            (inserted.id, true)
        }
    };

    let token = issue_jwt(user_id, &state.jwt)?;
    let profile = users::fetch_user_profile(&state.db, &state.ws, user_id).await?;

    Ok(Json(VerifyOtpResponse {
        token,
        is_new_user,
        profile,
    }))
}

async fn complete_profile(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<CompleteProfileRequest>,
) -> Result<Json<UserProfile>, ApiError> {
    let profile = users::apply_complete_profile(&state, auth.user_id, payload).await?;
    Ok(Json(profile))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_jwt_config() -> JwtConfig {
        JwtConfig::new("super-secret-test-key-0123456789", 3600).expect("jwt config")
    }

    #[test]
    fn jwt_issue_and_verify_roundtrip() {
        let cfg = test_jwt_config();
        let user_id = Uuid::new_v4();

        let token = issue_jwt(user_id, &cfg).expect("issue jwt");
        let verified = verify_jwt(&token, &cfg).expect("verify jwt");
        assert_eq!(verified, user_id);
    }

    #[test]
    fn jwt_rejects_wrong_secret_and_tampered_tokens() {
        let cfg = test_jwt_config();
        let other = JwtConfig::new("different-secret-key-0123456789", 3600).expect("other config");
        let token = issue_jwt(Uuid::new_v4(), &cfg).expect("issue jwt");

        assert!(verify_jwt(&token, &other).is_err());
        assert!(verify_jwt("not.a.jwt", &cfg).is_err());
    }

    #[test]
    fn jwt_rejects_expired_token() {
        let cfg = test_jwt_config();
        let past = Utc::now().timestamp() - 60;
        let claims = Claims {
            sub: Uuid::new_v4().to_string(),
            iat: usize::try_from(past - 60).unwrap_or(0),
            exp: usize::try_from(past).unwrap_or(0),
        };
        let key = EncodingKey::from_secret(cfg.secret.as_bytes()).expect("encoding key");
        let expired = jsonwebtoken::encode(&Header::new(Algorithm::HS256), &claims, &key)
            .expect("encode expired token");

        assert!(verify_jwt(&expired, &cfg).is_err());
    }

    #[test]
    fn extract_bearer_token_handles_valid_and_invalid_headers() {
        assert_eq!(
            extract_bearer_token("Bearer abc.def.ghi"),
            Some("abc.def.ghi")
        );
        assert_eq!(extract_bearer_token("  Bearer   tok  "), Some("tok"));
        assert_eq!(extract_bearer_token("Basic abc"), None);
        assert_eq!(extract_bearer_token("Bearer "), None);
        assert_eq!(extract_bearer_token(""), None);
    }

    #[test]
    fn hash_otp_code_is_deterministic_and_phone_scoped() {
        let h1 = hash_otp_code("+15550101234", "123456");
        let h2 = hash_otp_code("+15550101234", "123456");
        let h3 = hash_otp_code("+15550109999", "123456");
        assert_eq!(h1, h2);
        assert_ne!(h1, h3);
        assert_eq!(h1.len(), 64);
    }
}
