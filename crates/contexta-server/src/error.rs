//! HTTP error responses wrapping [`contexta_common::ContextaError`].

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use contexta_common::ContextaError;

use crate::sms::SmsError;
use crate::storage::StorageError;

/// Axum-compatible API error wrapping [`ContextaError`].
#[derive(Debug)]
pub struct ApiError {
    pub error: ContextaError,
    status_override: Option<StatusCode>,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl ApiError {
    fn new(error: ContextaError) -> Self {
        Self {
            error,
            status_override: None,
        }
    }

    /// Creates a `400 Bad Request` validation error.
    pub fn validation(msg: impl Into<String>) -> Self {
        Self::new(ContextaError::Validation(msg.into()))
    }

    /// Creates a `401 Unauthorized` error.
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self::new(ContextaError::Unauthorized(msg.into()))
    }

    /// Creates a `403 Forbidden` error (serialized using `ContextaError::Unauthorized`).
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            error: ContextaError::Unauthorized(msg.into()),
            status_override: Some(StatusCode::FORBIDDEN),
        }
    }

    /// Creates a `404 Not Found` error.
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new(ContextaError::NotFound(msg.into()))
    }

    /// Creates a `409 Conflict` error.
    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::new(ContextaError::Conflict(msg.into()))
    }

    /// Creates a `429 Too Many Requests` error.
    pub fn rate_limited(msg: impl Into<String>) -> Self {
        Self::new(ContextaError::RateLimited(msg.into()))
    }

    /// Creates a `500 Internal Server Error`.
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(ContextaError::Internal(msg.into()))
    }

    /// Maps the underlying [`ContextaError`] variant to an HTTP [`StatusCode`].
    pub fn status_code(&self) -> StatusCode {
        if let Some(code) = self.status_override {
            return code;
        }
        match &self.error {
            ContextaError::Validation(_) => StatusCode::BAD_REQUEST,
            ContextaError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            ContextaError::NotFound(_) => StatusCode::NOT_FOUND,
            ContextaError::Conflict(_) => StatusCode::CONFLICT,
            ContextaError::RateLimited(_) => StatusCode::TOO_MANY_REQUESTS,
            ContextaError::Network(_) => StatusCode::BAD_GATEWAY,
            ContextaError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl From<ContextaError> for ApiError {
    fn from(value: ContextaError) -> Self {
        Self::new(value)
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::RowNotFound => Self::not_found("resource not found"),
            sqlx::Error::Database(db_err) if db_err.code().as_deref() == Some("23505") => {
                Self::conflict("resource already exists")
            }
            _ => {
                tracing::error!(error = %err, "database query failed");
                Self::internal("internal database error")
            }
        }
    }
}

impl From<SmsError> for ApiError {
    fn from(err: SmsError) -> Self {
        match err {
            SmsError::InvalidPhone(phone) => Self::validation(format!("invalid phone: {phone}")),
            SmsError::InvalidCode => Self::validation("invalid OTP code format"),
            SmsError::DeliveryFailed(reason) => Self::new(ContextaError::Network(reason)),
        }
    }
}

impl From<StorageError> for ApiError {
    fn from(err: StorageError) -> Self {
        match err {
            StorageError::InvalidKey(key) => {
                Self::validation(format!("invalid storage key: {key}"))
            }
            StorageError::NotFound(key) => Self::not_found(format!("object not found: {key}")),
            StorageError::Io(reason) => {
                tracing::error!(error = %reason, "storage operation failed");
                Self::internal("storage error")
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status_code(), Json(self.error)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_contexta_errors_to_expected_http_statuses() {
        assert_eq!(
            ApiError::validation("bad").status_code(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ApiError::unauthorized("no").status_code(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            ApiError::not_found("missing").status_code(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ApiError::conflict("dup").status_code(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            ApiError::rate_limited("slow down").status_code(),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            ApiError::from(ContextaError::Network("upstream".to_owned())).status_code(),
            StatusCode::BAD_GATEWAY
        );
        assert_eq!(
            ApiError::forbidden("blocked").status_code(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            ApiError::internal("boom").status_code(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}
