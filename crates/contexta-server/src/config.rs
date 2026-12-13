//! Environment-driven server configuration.

use std::net::SocketAddr;
use std::path::PathBuf;

use thiserror::Error;

/// Default address the HTTP/WebSocket server binds to when `BIND_ADDR` is unset.
pub const DEFAULT_BIND_ADDR: &str = "0.0.0.0:3000";

/// Default local directory for stored attachments when `STORAGE_DIR` is unset.
pub const DEFAULT_STORAGE_DIR: &str = "./data/storage";

/// Default JWT access token lifetime in seconds (7 days).
pub const DEFAULT_JWT_TTL_SECS: i64 = 60 * 60 * 24 * 7;

/// Minimum length accepted for `JWT_SECRET`.
pub const MIN_JWT_SECRET_LEN: usize = 16;

/// Errors raised while loading and validating [`ServerConfig`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    /// Required environment variable is missing or empty.
    #[error("missing required environment variable: {0}")]
    Missing(&'static str),
    /// Environment variable value failed validation.
    #[error("invalid value for {var}: {reason}")]
    Invalid { var: &'static str, reason: String },
}

/// JWT signing and expiration configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwtConfig {
    pub secret: String,
    pub ttl_secs: i64,
}

impl JwtConfig {
    /// Creates a new [`JwtConfig`] after enforcing minimum secret length and positive TTL.
    pub fn new(secret: impl Into<String>, ttl_secs: i64) -> Result<Self, ConfigError> {
        let secret = secret.into();
        if secret.trim().len() < MIN_JWT_SECRET_LEN {
            return Err(ConfigError::Invalid {
                var: "JWT_SECRET",
                reason: format!("must be at least {MIN_JWT_SECRET_LEN} characters long"),
            });
        }
        if ttl_secs <= 0 {
            return Err(ConfigError::Invalid {
                var: "JWT_TTL_SECS",
                reason: "must be greater than zero".to_owned(),
            });
        }
        Ok(Self { secret, ttl_secs })
    }
}

/// Top-level runtime configuration for `contexta-server`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    pub database_url: String,
    pub jwt: JwtConfig,
    pub bind_addr: SocketAddr,
    pub storage_dir: PathBuf,
}

impl ServerConfig {
    /// Loads [`ServerConfig`] from process environment variables.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Loads [`ServerConfig`] using a custom lookup function (ideal for isolated unit tests).
    pub fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let database_url = lookup("DATABASE_URL")
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .ok_or(ConfigError::Missing("DATABASE_URL"))?;

        let jwt_secret = lookup("JWT_SECRET")
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .ok_or(ConfigError::Missing("JWT_SECRET"))?;

        let jwt_ttl_secs = match lookup("JWT_TTL_SECS")
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
        {
            Some(raw) => raw.parse::<i64>().map_err(|err| ConfigError::Invalid {
                var: "JWT_TTL_SECS",
                reason: err.to_string(),
            })?,
            None => DEFAULT_JWT_TTL_SECS,
        };

        let jwt = JwtConfig::new(jwt_secret, jwt_ttl_secs)?;

        let bind_addr_raw = lookup("BIND_ADDR")
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_BIND_ADDR.to_owned());

        let bind_addr =
            bind_addr_raw
                .parse::<SocketAddr>()
                .map_err(|err| ConfigError::Invalid {
                    var: "BIND_ADDR",
                    reason: err.to_string(),
                })?;

        let storage_dir = lookup("STORAGE_DIR")
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_STORAGE_DIR));

        Ok(Self {
            database_url,
            jwt,
            bind_addr,
            storage_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn map_lookup(entries: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = entries
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn loads_defaults_when_optional_vars_are_omitted() {
        let cfg = ServerConfig::from_lookup(map_lookup(&[
            (
                "DATABASE_URL",
                "postgres://contexta:contexta@localhost:5432/contexta",
            ),
            ("JWT_SECRET", "super-secret-jwt-key-for-tests-1234"),
        ]))
        .expect("load config");

        assert_eq!(cfg.bind_addr, DEFAULT_BIND_ADDR.parse().unwrap());
        assert_eq!(cfg.storage_dir, PathBuf::from(DEFAULT_STORAGE_DIR));
        assert_eq!(cfg.jwt.ttl_secs, DEFAULT_JWT_TTL_SECS);
    }

    #[test]
    fn loads_custom_overrides() {
        let cfg = ServerConfig::from_lookup(map_lookup(&[
            ("DATABASE_URL", "postgres://localhost/test"),
            ("JWT_SECRET", "0123456789abcdef0123456789abcdef"),
            ("JWT_TTL_SECS", "3600"),
            ("BIND_ADDR", "127.0.0.1:8080"),
            ("STORAGE_DIR", "/tmp/contexta-storage"),
        ]))
        .expect("load config");

        assert_eq!(cfg.bind_addr, "127.0.0.1:8080".parse().unwrap());
        assert_eq!(cfg.storage_dir, PathBuf::from("/tmp/contexta-storage"));
        assert_eq!(cfg.jwt.ttl_secs, 3600);
    }

    #[test]
    fn rejects_missing_and_invalid_values() {
        assert_eq!(
            ServerConfig::from_lookup(map_lookup(&[])),
            Err(ConfigError::Missing("DATABASE_URL"))
        );

        assert_eq!(
            ServerConfig::from_lookup(map_lookup(&[("DATABASE_URL", "postgres://localhost/db")])),
            Err(ConfigError::Missing("JWT_SECRET"))
        );

        assert!(matches!(
            ServerConfig::from_lookup(map_lookup(&[
                ("DATABASE_URL", "postgres://localhost/db"),
                ("JWT_SECRET", "short"),
            ])),
            Err(ConfigError::Invalid {
                var: "JWT_SECRET",
                ..
            })
        ));

        assert!(matches!(
            ServerConfig::from_lookup(map_lookup(&[
                ("DATABASE_URL", "postgres://localhost/db"),
                ("JWT_SECRET", "0123456789abcdef"),
                ("BIND_ADDR", "not-an-addr"),
            ])),
            Err(ConfigError::Invalid {
                var: "BIND_ADDR",
                ..
            })
        ));
    }
}
