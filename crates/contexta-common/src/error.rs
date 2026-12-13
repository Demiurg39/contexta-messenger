//! Shared error types across Contexta server and client crates.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Shared application-level error variants serializable across API boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
#[serde(tag = "code", content = "message", rename_all = "snake_case")]
pub enum ContextaError {
    /// Request parameters failed validation.
    #[error("validation error: {0}")]
    Validation(String),
    /// Caller is unauthenticated or lacks permission.
    #[error("unauthorized: {0}")]
    Unauthorized(String),
    /// Requested resource was not found.
    #[error("not found: {0}")]
    NotFound(String),
    /// Resource conflict (for example, duplicate username).
    #[error("conflict: {0}")]
    Conflict(String),
    /// Rate limit exceeded (for example, OTP resend throttling).
    #[error("rate limited: {0}")]
    RateLimited(String),
    /// Network or transport failure.
    #[error("network error: {0}")]
    Network(String),
    /// Unexpected internal error.
    #[error("internal error: {0}")]
    Internal(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_json_roundtrip_and_display() {
        let cases = [
            ContextaError::Validation("invalid phone".to_owned()),
            ContextaError::Unauthorized("expired token".to_owned()),
            ContextaError::NotFound("chat missing".to_owned()),
            ContextaError::Conflict("username taken".to_owned()),
            ContextaError::RateLimited("wait 60s".to_owned()),
            ContextaError::Network("timeout".to_owned()),
            ContextaError::Internal("db failure".to_owned()),
        ];

        for err in cases {
            assert!(!err.to_string().is_empty());
            let json = serde_json::to_string(&err).expect("serialize error");
            let decoded: ContextaError = serde_json::from_str(&json).expect("deserialize error");
            assert_eq!(decoded, err);
        }
    }
}
