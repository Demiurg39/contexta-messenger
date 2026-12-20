//! Optional System-1 OpenRouter Decisions v1 client (`POST {base_url}/decisions`).
//!
//! Used as a fast, low-cost pre-gate for Tier-2 Anti-Fraud classification and Digital Twin
//! conflict / trivial-acknowledgment filtering when `AI_DECISION_MODEL` is configured.
//! When unset or on any HTTP/timeout/parse failure, callers silently fall back to the existing
//! heuristic/LLM pipeline without interrupting message processing.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use serde::{Deserialize, Serialize};

use crate::ai::traits::AiError;
use crate::config::AiConfig;

/// Strict HTTP timeout (in seconds) for System-1 decision calls so they never stall pipelines.
pub const DECISION_TIMEOUT_SECS: u64 = 4;

/// Question definition for the OpenRouter Decisions v1 API.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DecisionQuestion {
    /// Continuous probability score in `[0.0, 1.0]`.
    Noul {
        instructions: String,
        criteria: BTreeMap<String, String>,
    },
    /// Discrete classification over the keys in `criteria`.
    Choice {
        instructions: String,
        criteria: BTreeMap<String, String>,
    },
}

/// Answer returned by OpenRouter Decisions v1 for a single question key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DecisionAnswer {
    /// Continuous score (`noul` in `[0.0, 1.0]`). Note: live OpenRouter omits `confidence` on `noul`.
    Noul {
        noul: f64,
        #[serde(default)]
        confidence: Option<f64>,
    },
    /// Discrete classification with per-option probability distribution.
    Choice {
        choice: String,
        #[serde(default)]
        probabilities: HashMap<String, f64>,
        #[serde(default)]
        confidence: Option<f64>,
    },
}

/// Parsed response body from `POST {base_url}/decisions`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DecisionResponse {
    pub answers: HashMap<String, DecisionAnswer>,
}

impl DecisionResponse {
    /// Extracts the `noul` probability score for `key` if present and of type `noul`.
    pub fn noul(&self, key: &str) -> Option<f64> {
        match self.answers.get(key) {
            Some(DecisionAnswer::Noul { noul, .. }) if noul.is_finite() => Some(*noul),
            _ => None,
        }
    }

    /// Extracts the chosen label for `key` if present and of type `choice`.
    pub fn choice(&self, key: &str) -> Option<&str> {
        match self.answers.get(key) {
            Some(DecisionAnswer::Choice { choice, .. }) => Some(choice.as_str()),
            _ => None,
        }
    }

    /// Extracts the confidence (or winning probability) for a `choice` answer.
    pub fn choice_confidence(&self, key: &str) -> Option<f64> {
        match self.answers.get(key) {
            Some(DecisionAnswer::Choice {
                choice,
                probabilities,
                confidence,
            }) => confidence
                .filter(|c| c.is_finite())
                .or_else(|| probabilities.get(choice).copied().filter(|p| p.is_finite())),
            Some(DecisionAnswer::Noul { confidence, .. }) => confidence.filter(|c| c.is_finite()),
            None => None,
        }
    }
}

/// Async trait hiding the System-1 Decision Gate behind a clean DI boundary.
#[async_trait]
pub trait DecisionGate: Send + Sync {
    /// Returns `true` when an active decision model is configured.
    fn is_enabled(&self) -> bool {
        true
    }

    /// Evaluates one or more structured `questions` against `state` in a single request.
    async fn decide(
        &self,
        state: &str,
        questions: BTreeMap<String, DecisionQuestion>,
    ) -> Result<DecisionResponse, AiError>;
}

/// Disabled no-op decision gate used when `AI_DECISION_MODEL` or `AI_API_KEY` is absent.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopDecisionGate;

#[async_trait]
impl DecisionGate for NoopDecisionGate {
    fn is_enabled(&self) -> bool {
        false
    }

    async fn decide(
        &self,
        _state: &str,
        _questions: BTreeMap<String, DecisionQuestion>,
    ) -> Result<DecisionResponse, AiError> {
        Err(AiError::Disabled)
    }
}

#[derive(Serialize)]
struct DecisionsRequest<'a> {
    model: &'a str,
    state: &'a str,
    questions: &'a BTreeMap<String, DecisionQuestion>,
}

/// OpenRouter Decisions v1 HTTP client (`POST {base_url}/decisions`).
#[derive(Clone)]
pub struct OpenRouterDecisionClient {
    http: reqwest::Client,
    base_url: String,
    model: String,
}

impl OpenRouterDecisionClient {
    /// Builds a client from [`AiConfig`] when `AI_ENABLED=true`, `AI_API_KEY` is set, and
    /// `AI_DECISION_MODEL` is configured. Returns `Ok(None)` when disabled/unconfigured.
    pub fn from_config(config: &AiConfig) -> Result<Option<Self>, AiError> {
        if !config.is_active() {
            return Ok(None);
        }
        let Some(model) = config
            .decision_model
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty())
        else {
            return Ok(None);
        };
        let Some(api_key) = config
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        else {
            return Ok(None);
        };

        Self::with_timeout(
            &config.base_url,
            api_key,
            model,
            Duration::from_secs(DECISION_TIMEOUT_SECS),
        )
        .map(Some)
    }

    /// Builds a client with an explicit timeout (useful for deterministic unit tests).
    pub fn with_timeout(
        base_url: &str,
        api_key: &str,
        model: &str,
        timeout: Duration,
    ) -> Result<Self, AiError> {
        let mut headers = HeaderMap::new();
        let auth_val = HeaderValue::from_str(&format!("Bearer {api_key}"))
            .map_err(|err| AiError::Upstream(format!("invalid AI_API_KEY header: {err}")))?;
        headers.insert(AUTHORIZATION, auth_val);
        headers.insert("X-Title", HeaderValue::from_static("Contexta"));

        let http = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(timeout)
            .build()
            .map_err(|err| {
                AiError::Upstream(format!("failed to build decision HTTP client: {err}"))
            })?;

        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            model: model.to_owned(),
        })
    }
}

#[async_trait]
impl DecisionGate for OpenRouterDecisionClient {
    async fn decide(
        &self,
        state: &str,
        questions: BTreeMap<String, DecisionQuestion>,
    ) -> Result<DecisionResponse, AiError> {
        let url = format!("{}/decisions", self.base_url);
        let payload = DecisionsRequest {
            model: &self.model,
            state,
            questions: &questions,
        };

        let response = self
            .http
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|err| AiError::Upstream(format!("decisions request failed: {err}")))?;

        let status = response.status();
        let body = response.text().await.map_err(|err| {
            AiError::Upstream(format!("failed reading decisions response: {err}"))
        })?;

        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AiError::RateLimited(truncate_body(&body)));
        }
        if !status.is_success() {
            return Err(AiError::Upstream(format!(
                "HTTP {}: {}",
                status.as_u16(),
                truncate_body(&body)
            )));
        }

        serde_json::from_str::<DecisionResponse>(&body).map_err(|err| {
            AiError::InvalidResponse(format!(
                "failed to parse decisions JSON: {err} (body: {})",
                truncate_body(&body)
            ))
        })
    }
}

fn truncate_body(body: &str) -> String {
    const MAX: usize = 240;
    let trimmed = body.trim();
    if trimmed.chars().count() <= MAX {
        trimmed.to_owned()
    } else {
        let head: String = trimmed.chars().take(MAX).collect();
        format!("{head}...")
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use axum::routing::post;
    use axum::{Json, Router};
    use serde_json::{json, Value};

    use super::*;

    async fn spawn_mock_decisions_server(router: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock server");
        let addr = listener.local_addr().expect("local addr");
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        format!("http://{addr}")
    }

    #[test]
    fn parses_live_openrouter_choice_and_noul_without_noul_confidence() {
        let raw = json!({
            "model": "perplexity/pplx-decider-v1.3-20261112",
            "answers": {
                "category": {
                    "type": "choice",
                    "choice": "otp_theft",
                    "probabilities": {
                        "safe": 0.0007,
                        "otp_theft": 0.9932,
                        "phishing": 0.0016,
                        "social_engineering": 0.0045
                    },
                    "confidence": 0.9909
                },
                "is_scam": {
                    "type": "noul",
                    "noul": 0.9939
                }
            },
            "usage": {"input_tokens": 154, "output_tokens": 2},
            "id": "gen-dec-test",
            "provider": "Perplexity"
        });

        let parsed: DecisionResponse =
            serde_json::from_value(raw).expect("deserialize live response");
        assert_eq!(parsed.choice("category"), Some("otp_theft"));
        assert!((parsed.choice_confidence("category").unwrap() - 0.9909).abs() < 1e-6);
        assert!((parsed.noul("is_scam").unwrap() - 0.9939).abs() < 1e-6);
    }

    #[tokio::test]
    async fn client_sends_expected_schema_and_parses_response() {
        let router = Router::new().route(
            "/decisions",
            post(|Json(body): Json<Value>| async move {
                assert_eq!(body["model"], "perplexity/pplx-decider-v1.3:free");
                assert_eq!(body["questions"]["is_conflict"]["type"], "noul");
                assert_eq!(body["questions"]["category"]["type"], "choice");
                Json(json!({
                    "answers": {
                        "is_conflict": { "type": "noul", "noul": 0.82, "confidence": 0.91 },
                        "category": {
                            "type": "choice",
                            "choice": "phishing",
                            "probabilities": { "safe": 0.05, "phishing": 0.95 },
                            "confidence": 0.95
                        }
                    }
                }))
            }),
        );

        let base_url = spawn_mock_decisions_server(router).await;
        let client = OpenRouterDecisionClient::with_timeout(
            &base_url,
            "test-key",
            "perplexity/pplx-decider-v1.3:free",
            Duration::from_secs(2),
        )
        .expect("build client");

        let mut questions = BTreeMap::new();
        questions.insert(
            "is_conflict".to_owned(),
            DecisionQuestion::Noul {
                instructions: "Rate conflict".to_owned(),
                criteria: BTreeMap::from([
                    ("0".to_owned(), "Calm".to_owned()),
                    ("1".to_owned(), "Angry".to_owned()),
                ]),
            },
        );
        questions.insert(
            "category".to_owned(),
            DecisionQuestion::Choice {
                instructions: "Classify".to_owned(),
                criteria: BTreeMap::from([
                    ("safe".to_owned(), "Normal".to_owned()),
                    ("phishing".to_owned(), "Phishing".to_owned()),
                ]),
            },
        );

        let res = client
            .decide("sample state", questions)
            .await
            .expect("decision response");
        assert!((res.noul("is_conflict").unwrap() - 0.82).abs() < 1e-6);
        assert_eq!(res.choice("category"), Some("phishing"));
    }

    #[tokio::test]
    async fn client_handles_http_errors_and_timeouts_without_panicking() {
        let router = Router::new().route(
            "/decisions",
            post(|| async { (StatusCode::INTERNAL_SERVER_ERROR, "upstream down") }),
        );
        let base_url = spawn_mock_decisions_server(router).await;
        let client = OpenRouterDecisionClient::with_timeout(
            &base_url,
            "test-key",
            "perplexity/pplx-decider-v1.3:free",
            Duration::from_secs(2),
        )
        .expect("build client");

        let err = client
            .decide("hello", BTreeMap::new())
            .await
            .expect_err("expected upstream error");
        assert!(matches!(err, AiError::Upstream(_)));

        // Slow endpoint triggers strict timeout cleanly.
        let slow_router = Router::new().route(
            "/decisions",
            post(|| async {
                tokio::time::sleep(Duration::from_millis(250)).await;
                Json(json!({ "answers": {} }))
            }),
        );
        let slow_url = spawn_mock_decisions_server(slow_router).await;
        let fast_timeout_client = OpenRouterDecisionClient::with_timeout(
            &slow_url,
            "test-key",
            "perplexity/pplx-decider-v1.3:free",
            Duration::from_millis(50),
        )
        .expect("build client");

        let timeout_err = fast_timeout_client
            .decide("hello", BTreeMap::new())
            .await
            .expect_err("expected timeout error");
        assert!(matches!(timeout_err, AiError::Upstream(_)));
    }
}
