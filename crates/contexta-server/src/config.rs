//! Environment-driven server and AI configuration.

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

/// Default OpenAI-compatible AI API base URL (OpenRouter).
pub const DEFAULT_AI_BASE_URL: &str = "https://openrouter.ai/api/v1";

/// Default chat completion model identifier.
pub const DEFAULT_AI_CHAT_MODEL: &str = "nvidia/nemotron-3.5-lightning:free";

/// Default text embedding model identifier.
pub const DEFAULT_AI_EMBEDDING_MODEL: &str = "nvidia/nemotron-3.5-embed-1b:free";

/// Default audio transcription model identifier.
pub const DEFAULT_AI_TRANSCRIPTION_MODEL: &str = "fish-audio/transcribe-2-pro:free";

/// Default cosine similarity threshold for attaching a message to an existing thread.
pub const DEFAULT_AI_THREAD_SIMILARITY_THRESHOLD: f32 = 0.55;

/// Default number of new text/voice messages per chat before triggering batch memory extraction.
pub const DEFAULT_AI_MEMORY_BATCH_SIZE: u32 = 5;

/// Default debounce window in seconds before the Digital Twin evaluates incoming bursts.
pub const DEFAULT_AI_TWIN_DEBOUNCE_SECS: u64 = 4;

/// Default debounce window in milliseconds before the Digital Twin evaluates incoming bursts.
pub const DEFAULT_AI_TWIN_DEBOUNCE_MS: u64 = DEFAULT_AI_TWIN_DEBOUNCE_SECS * 1_000;

/// Default offline delay in seconds before the Digital Twin sends an AutoReply when a user disconnects.
pub const DEFAULT_AI_TWIN_OFFLINE_DELAY_SECS: u64 = 120;

/// Default pause in milliseconds between consecutive multi-bubble Digital Twin AutoReply messages.
pub const DEFAULT_AI_TWIN_BURST_DELAY_MS: u64 = 1_800;

/// Default idle window in seconds before a chat's buffered session is flushed to the Unified Digest.
pub const DEFAULT_AI_SESSION_IDLE_SECS: u64 = 300;

/// Default accelerated flush delay in seconds after all participants in a chat go offline.
pub const DEFAULT_AI_SESSION_OFFLINE_SECS: u64 = 120;

/// Default maximum buffered messages per chat before forcing an immediate session digest flush.
pub const DEFAULT_AI_SESSION_MAX_MESSAGES: usize = 15;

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

/// Optional OpenAI-compatible AI engine configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct AiConfig {
    pub enabled: bool,
    pub base_url: String,
    pub api_key: Option<String>,
    pub chat_model: String,
    pub decision_model: Option<String>,
    pub embedding_model: String,
    pub embedding_fallback_model: Option<String>,
    pub transcription_model: String,
    pub thread_similarity_threshold: f32,
    pub memory_batch_size: u32,
    pub twin_debounce_ms: u64,
    pub twin_debounce_secs: u64,
    pub twin_offline_delay_secs: u64,
    pub twin_burst_delay_ms: u64,
    pub session_idle_secs: u64,
    pub session_offline_secs: u64,
    pub session_max_messages: usize,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: DEFAULT_AI_BASE_URL.to_owned(),
            api_key: None,
            chat_model: DEFAULT_AI_CHAT_MODEL.to_owned(),
            decision_model: None,
            embedding_model: DEFAULT_AI_EMBEDDING_MODEL.to_owned(),
            embedding_fallback_model: None,
            transcription_model: DEFAULT_AI_TRANSCRIPTION_MODEL.to_owned(),
            thread_similarity_threshold: DEFAULT_AI_THREAD_SIMILARITY_THRESHOLD,
            memory_batch_size: DEFAULT_AI_MEMORY_BATCH_SIZE,
            twin_debounce_ms: DEFAULT_AI_TWIN_DEBOUNCE_MS,
            twin_debounce_secs: DEFAULT_AI_TWIN_DEBOUNCE_SECS,
            twin_offline_delay_secs: DEFAULT_AI_TWIN_OFFLINE_DELAY_SECS,
            twin_burst_delay_ms: DEFAULT_AI_TWIN_BURST_DELAY_MS,
            session_idle_secs: DEFAULT_AI_SESSION_IDLE_SECS,
            session_offline_secs: DEFAULT_AI_SESSION_OFFLINE_SECS,
            session_max_messages: DEFAULT_AI_SESSION_MAX_MESSAGES,
        }
    }
}

impl AiConfig {
    /// Returns `true` when AI is explicitly enabled and a non-empty API key is configured.
    pub fn is_active(&self) -> bool {
        self.enabled
            && self
                .api_key
                .as_deref()
                .is_some_and(|key| !key.trim().is_empty())
    }

    /// Loads [`AiConfig`] using a lookup function, applying safe defaults when omitted.
    pub fn from_lookup<F>(lookup: &F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let enabled = match non_empty(lookup("AI_ENABLED")) {
            Some(raw) => match raw.to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" => true,
                "false" | "0" | "no" => false,
                _ => {
                    return Err(ConfigError::Invalid {
                        var: "AI_ENABLED",
                        reason: "must be a boolean (true/false)".to_owned(),
                    });
                }
            },
            None => false,
        };

        let base_url = non_empty(lookup("AI_BASE_URL"))
            .unwrap_or_else(|| DEFAULT_AI_BASE_URL.to_owned())
            .trim_end_matches('/')
            .to_owned();

        let api_key = non_empty(lookup("AI_API_KEY"));

        let chat_model =
            non_empty(lookup("AI_CHAT_MODEL")).unwrap_or_else(|| DEFAULT_AI_CHAT_MODEL.to_owned());

        let decision_model = non_empty(lookup("AI_DECISION_MODEL"));

        let embedding_model = non_empty(lookup("AI_EMBEDDING_MODEL"))
            .unwrap_or_else(|| DEFAULT_AI_EMBEDDING_MODEL.to_owned());

        let embedding_fallback_model = non_empty(lookup("AI_EMBEDDING_FALLBACK_MODEL"));

        let transcription_model = non_empty(lookup("AI_TRANSCRIPTION_MODEL"))
            .unwrap_or_else(|| DEFAULT_AI_TRANSCRIPTION_MODEL.to_owned());

        let thread_similarity_threshold = match non_empty(lookup("AI_THREAD_SIMILARITY_THRESHOLD"))
        {
            Some(raw) => {
                let value = raw.parse::<f32>().map_err(|err| ConfigError::Invalid {
                    var: "AI_THREAD_SIMILARITY_THRESHOLD",
                    reason: err.to_string(),
                })?;
                if !(0.0..=1.0).contains(&value) || !value.is_finite() {
                    return Err(ConfigError::Invalid {
                        var: "AI_THREAD_SIMILARITY_THRESHOLD",
                        reason: "must be between 0.0 and 1.0".to_owned(),
                    });
                }
                value
            }
            None => DEFAULT_AI_THREAD_SIMILARITY_THRESHOLD,
        };

        let memory_batch_size = match non_empty(lookup("AI_MEMORY_BATCH_SIZE")) {
            Some(raw) => {
                let value = raw.parse::<u32>().map_err(|err| ConfigError::Invalid {
                    var: "AI_MEMORY_BATCH_SIZE",
                    reason: err.to_string(),
                })?;
                if value == 0 {
                    return Err(ConfigError::Invalid {
                        var: "AI_MEMORY_BATCH_SIZE",
                        reason: "must be at least 1".to_owned(),
                    });
                }
                value
            }
            None => DEFAULT_AI_MEMORY_BATCH_SIZE,
        };

        let twin_debounce_secs = match non_empty(lookup("AI_TWIN_DEBOUNCE_SECS")) {
            Some(raw) => raw.parse::<u64>().map_err(|err| ConfigError::Invalid {
                var: "AI_TWIN_DEBOUNCE_SECS",
                reason: err.to_string(),
            })?,
            None => DEFAULT_AI_TWIN_DEBOUNCE_SECS,
        };

        let twin_debounce_ms = if non_empty(lookup("AI_TWIN_DEBOUNCE_SECS")).is_some() {
            twin_debounce_secs.saturating_mul(1_000)
        } else {
            match non_empty(lookup("AI_TWIN_DEBOUNCE_MS")) {
                Some(raw) => raw.parse::<u64>().map_err(|err| ConfigError::Invalid {
                    var: "AI_TWIN_DEBOUNCE_MS",
                    reason: err.to_string(),
                })?,
                None => DEFAULT_AI_TWIN_DEBOUNCE_MS,
            }
        };

        let twin_offline_delay_secs = match non_empty(lookup("AI_TWIN_OFFLINE_DELAY_SECS")) {
            Some(raw) => raw.parse::<u64>().map_err(|err| ConfigError::Invalid {
                var: "AI_TWIN_OFFLINE_DELAY_SECS",
                reason: err.to_string(),
            })?,
            None => DEFAULT_AI_TWIN_OFFLINE_DELAY_SECS,
        };

        let twin_burst_delay_ms = match non_empty(lookup("AI_TWIN_BURST_DELAY_MS")) {
            Some(raw) => raw.parse::<u64>().map_err(|err| ConfigError::Invalid {
                var: "AI_TWIN_BURST_DELAY_MS",
                reason: err.to_string(),
            })?,
            None => DEFAULT_AI_TWIN_BURST_DELAY_MS,
        };

        let session_idle_secs = match non_empty(lookup("AI_SESSION_IDLE_SECS")) {
            Some(raw) => {
                let value = raw.parse::<u64>().map_err(|err| ConfigError::Invalid {
                    var: "AI_SESSION_IDLE_SECS",
                    reason: err.to_string(),
                })?;
                if value == 0 {
                    return Err(ConfigError::Invalid {
                        var: "AI_SESSION_IDLE_SECS",
                        reason: "must be at least 1".to_owned(),
                    });
                }
                value
            }
            None => DEFAULT_AI_SESSION_IDLE_SECS,
        };

        let session_offline_secs = match non_empty(lookup("AI_SESSION_OFFLINE_SECS")) {
            Some(raw) => {
                let value = raw.parse::<u64>().map_err(|err| ConfigError::Invalid {
                    var: "AI_SESSION_OFFLINE_SECS",
                    reason: err.to_string(),
                })?;
                if value == 0 {
                    return Err(ConfigError::Invalid {
                        var: "AI_SESSION_OFFLINE_SECS",
                        reason: "must be at least 1".to_owned(),
                    });
                }
                value
            }
            None => DEFAULT_AI_SESSION_OFFLINE_SECS,
        };

        let session_max_messages = match non_empty(lookup("AI_SESSION_MAX_MESSAGES")) {
            Some(raw) => {
                let value = raw.parse::<usize>().map_err(|err| ConfigError::Invalid {
                    var: "AI_SESSION_MAX_MESSAGES",
                    reason: err.to_string(),
                })?;
                if value == 0 {
                    return Err(ConfigError::Invalid {
                        var: "AI_SESSION_MAX_MESSAGES",
                        reason: "must be at least 1".to_owned(),
                    });
                }
                value
            }
            None => DEFAULT_AI_SESSION_MAX_MESSAGES,
        };

        Ok(Self {
            enabled,
            base_url,
            api_key,
            chat_model,
            decision_model,
            embedding_model,
            embedding_fallback_model,
            transcription_model,
            thread_similarity_threshold,
            memory_batch_size,
            twin_debounce_ms,
            twin_debounce_secs,
            twin_offline_delay_secs,
            twin_burst_delay_ms,
            session_idle_secs,
            session_offline_secs,
            session_max_messages,
        })
    }
}

/// Top-level runtime configuration for `contexta-server`.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerConfig {
    pub database_url: String,
    pub jwt: JwtConfig,
    pub bind_addr: SocketAddr,
    pub storage_dir: PathBuf,
    pub ai: AiConfig,
}

fn non_empty(val: Option<String>) -> Option<String> {
    val.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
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
        let database_url =
            non_empty(lookup("DATABASE_URL")).ok_or(ConfigError::Missing("DATABASE_URL"))?;

        let jwt_secret =
            non_empty(lookup("JWT_SECRET")).ok_or(ConfigError::Missing("JWT_SECRET"))?;

        let jwt_ttl_secs = match non_empty(lookup("JWT_TTL_SECS")) {
            Some(raw) => raw.parse::<i64>().map_err(|err| ConfigError::Invalid {
                var: "JWT_TTL_SECS",
                reason: err.to_string(),
            })?,
            None => DEFAULT_JWT_TTL_SECS,
        };

        let jwt = JwtConfig::new(jwt_secret, jwt_ttl_secs)?;

        let bind_addr_raw =
            non_empty(lookup("BIND_ADDR")).unwrap_or_else(|| DEFAULT_BIND_ADDR.to_owned());

        let bind_addr =
            bind_addr_raw
                .parse::<SocketAddr>()
                .map_err(|err| ConfigError::Invalid {
                    var: "BIND_ADDR",
                    reason: err.to_string(),
                })?;

        let storage_dir = non_empty(lookup("STORAGE_DIR"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_STORAGE_DIR));

        let ai = AiConfig::from_lookup(&lookup)?;

        Ok(Self {
            database_url,
            jwt,
            bind_addr,
            storage_dir,
            ai,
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
        assert!(!cfg.ai.enabled);
        assert!(!cfg.ai.is_active());
        assert_eq!(cfg.ai.base_url, DEFAULT_AI_BASE_URL);
        assert_eq!(cfg.ai.chat_model, DEFAULT_AI_CHAT_MODEL);
        assert_eq!(cfg.ai.embedding_model, DEFAULT_AI_EMBEDDING_MODEL);
        assert_eq!(cfg.ai.transcription_model, DEFAULT_AI_TRANSCRIPTION_MODEL);
        assert!(
            (cfg.ai.thread_similarity_threshold - DEFAULT_AI_THREAD_SIMILARITY_THRESHOLD).abs()
                < f32::EPSILON
        );
        assert_eq!(cfg.ai.memory_batch_size, DEFAULT_AI_MEMORY_BATCH_SIZE);
    }

    #[test]
    fn loads_custom_overrides_including_ai_settings() {
        let cfg = ServerConfig::from_lookup(map_lookup(&[
            ("DATABASE_URL", "postgres://localhost/test"),
            ("JWT_SECRET", "0123456789abcdef0123456789abcdef"),
            ("JWT_TTL_SECS", "3600"),
            ("BIND_ADDR", "127.0.0.1:8080"),
            ("STORAGE_DIR", "/tmp/contexta-storage"),
            ("AI_ENABLED", "true"),
            ("AI_BASE_URL", "https://openrouter.ai/api/v1/"),
            ("AI_API_KEY", "sk-or-test-key"),
            ("AI_CHAT_MODEL", "custom/chat"),
            ("AI_DECISION_MODEL", "perplexity/pplx-decider-v1.3:free"),
            ("AI_EMBEDDING_MODEL", "custom/embed"),
            ("AI_TRANSCRIPTION_MODEL", "custom/transcribe"),
            ("AI_THREAD_SIMILARITY_THRESHOLD", "0.82"),
            ("AI_MEMORY_BATCH_SIZE", "8"),
        ]))
        .expect("load config");

        assert_eq!(cfg.bind_addr, "127.0.0.1:8080".parse().unwrap());
        assert_eq!(cfg.storage_dir, PathBuf::from("/tmp/contexta-storage"));
        assert_eq!(cfg.jwt.ttl_secs, 3600);
        assert!(cfg.ai.is_active());
        assert_eq!(cfg.ai.base_url, "https://openrouter.ai/api/v1");
        assert_eq!(cfg.ai.chat_model, "custom/chat");
        assert_eq!(
            cfg.ai.decision_model.as_deref(),
            Some("perplexity/pplx-decider-v1.3:free")
        );
        assert_eq!(cfg.ai.embedding_model, "custom/embed");
        assert_eq!(cfg.ai.transcription_model, "custom/transcribe");
        assert!((cfg.ai.thread_similarity_threshold - 0.82).abs() < 1e-6);
        assert_eq!(cfg.ai.memory_batch_size, 8);
    }

    #[test]
    fn ai_is_inactive_when_enabled_without_api_key() {
        let cfg = ServerConfig::from_lookup(map_lookup(&[
            ("DATABASE_URL", "postgres://localhost/test"),
            ("JWT_SECRET", "0123456789abcdef0123456789abcdef"),
            ("AI_ENABLED", "true"),
            ("AI_API_KEY", "   "),
        ]))
        .expect("load config");

        assert!(cfg.ai.enabled);
        assert!(!cfg.ai.is_active());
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

        assert!(matches!(
            ServerConfig::from_lookup(map_lookup(&[
                ("DATABASE_URL", "postgres://localhost/db"),
                ("JWT_SECRET", "0123456789abcdef"),
                ("AI_THREAD_SIMILARITY_THRESHOLD", "1.5"),
            ])),
            Err(ConfigError::Invalid {
                var: "AI_THREAD_SIMILARITY_THRESHOLD",
                ..
            })
        ));

        assert!(matches!(
            ServerConfig::from_lookup(map_lookup(&[
                ("DATABASE_URL", "postgres://localhost/db"),
                ("JWT_SECRET", "0123456789abcdef"),
                ("AI_MEMORY_BATCH_SIZE", "0"),
            ])),
            Err(ConfigError::Invalid {
                var: "AI_MEMORY_BATCH_SIZE",
                ..
            })
        ));
    }
}
