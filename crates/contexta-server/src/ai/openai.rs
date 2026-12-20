//! OpenAI-compatible HTTP client (targeted at OpenRouter) with Matryoshka truncation,
//! L2 normalization, defensive JSON fence stripping, and graceful 429/5xx error handling.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, RETRY_AFTER};
use reqwest::multipart::{Form, Part};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};
use tokio::time::Instant;

use crate::ai::traits::{AiError, EmbeddingProvider, LlmProvider, TranscriptionProvider};
use crate::ai::EMBEDDING_DIM;
use crate::config::AiConfig;

/// Maximum number of concurrent in-flight AI API requests to protect free-tier rate limits.
pub const MAX_CONCURRENT_AI_REQUESTS: usize = 2;

/// Minimum spacing between consecutive outgoing AI HTTP requests.
pub const MIN_AI_REQUEST_SPACING: Duration = Duration::from_millis(250);

/// Maximum `Retry-After` duration (in seconds) honored before failing fast with `AiError::RateLimited`.
pub const MAX_RETRY_AFTER_SECS: u64 = 5;

/// Default backoff before a single retry on HTTP 429 when `Retry-After` is absent.
pub const DEFAULT_429_BACKOFF: Duration = Duration::from_secs(1);

/// Short backoff before a single retry on transient HTTP connect/timeout transport errors.
pub const TRANSIENT_CONNECT_RETRY_BACKOFF: Duration = Duration::from_millis(250);

/// Returns `true` when an error indicates OpenRouter/upstream model degradation (`DEGRADED`).
pub fn is_degraded_error(err: &AiError) -> bool {
    match err {
        AiError::Upstream(msg) => msg.to_ascii_uppercase().contains("DEGRADED"),
        _ => false,
    }
}

/// Returns `true` when an embedding error should trigger automatic fallback to
/// `AI_EMBEDDING_FALLBACK_MODEL` (HTTP 400 `DEGRADED`, HTTP 5xx, or transient network error).
pub fn is_embedding_fallback_trigger(err: &AiError) -> bool {
    match err {
        AiError::Upstream(msg) => {
            let upper = msg.to_ascii_uppercase();
            upper.contains("DEGRADED")
                || upper.contains("HTTP 5")
                || upper.contains("HTTP 400")
                || upper.contains("HTTP 404")
                || upper.contains("CONNECT")
                || upper.contains("TIMEOUT")
                || upper.contains("TIMED OUT")
                || upper.contains("PROVIDER ERROR")
                || !upper.starts_with("HTTP 401") && !upper.starts_with("HTTP 403")
        }
        AiError::RateLimited(_) => true,
        AiError::InvalidDimension { .. } | AiError::InvalidResponse(_) | AiError::Disabled => false,
    }
}

/// Truncates a Matryoshka embedding vector to [`EMBEDDING_DIM`] and L2-normalizes it to unit length.
///
/// Returns [`AiError::InvalidDimension`] if `raw.len() < EMBEDDING_DIM`, or
/// [`AiError::InvalidResponse`] if the vector norm is zero or non-finite.
pub fn normalize_embedding(mut raw: Vec<f32>) -> Result<Vec<f32>, AiError> {
    if raw.len() < EMBEDDING_DIM {
        return Err(AiError::InvalidDimension {
            expected: EMBEDDING_DIM,
            actual: raw.len(),
        });
    }
    raw.truncate(EMBEDDING_DIM);

    let sum_sq: f64 = raw
        .iter()
        .map(|&v| {
            let f = f64::from(v);
            f * f
        })
        .sum();
    let norm = sum_sq.sqrt();
    if !norm.is_finite() || norm <= f64::EPSILON {
        return Err(AiError::InvalidResponse(
            "embedding vector has zero or non-finite norm".to_owned(),
        ));
    }

    for v in &mut raw {
        *v = (f64::from(*v) / norm) as f32;
    }

    Ok(raw)
}

/// Strips `<think>...</think>` reasoning blocks (including an unclosed trailing `<think>`)
/// emitted by reasoning-capable models inside `message.content`.
pub fn strip_thinking_tags(raw: &str) -> String {
    let mut result = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start_idx) = rest.find("<think>") {
        result.push_str(&rest[..start_idx]);
        let after_open = &rest[start_idx + "<think>".len()..];
        if let Some(end_idx) = after_open.find("</think>") {
            rest = &after_open[end_idx + "</think>".len()..];
        } else {
            rest = "";
            break;
        }
    }
    result.push_str(rest);
    result.trim().to_owned()
}

/// Defensively strips markdown code fences (such as ```` ```json ... ``` ````) around LLM JSON output.
pub fn strip_json_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(after_start) = trimmed.strip_prefix("```") {
        let body = match after_start.find('\n') {
            Some(newline_idx) => &after_start[newline_idx + 1..],
            None => after_start,
        };
        let stripped = body.trim_end();
        let without_end = stripped.strip_suffix("```").unwrap_or(stripped);
        return without_end.trim();
    }

    // Also handle prose followed by a fenced block.
    if let Some(start_idx) = trimmed.find("```") {
        let after_start = &trimmed[start_idx + 3..];
        let body = match after_start.find('\n') {
            Some(newline_idx) => &after_start[newline_idx + 1..],
            None => after_start,
        };
        if let Some(end_idx) = body.rfind("```") {
            return body[..end_idx].trim();
        }
    }

    trimmed
}

/// Checks whether an OpenAI/OpenRouter HTTP 200 body actually carries an embedded `{"error": ...}` envelope.
fn extract_embedded_error(raw_body: &str) -> Option<AiError> {
    let val: Value = serde_json::from_str(raw_body).ok()?;
    let err_obj = val.get("error")?;
    if err_obj.is_null() {
        return None;
    }
    let code = err_obj.get("code").and_then(Value::as_u64);
    let message = err_obj
        .get("message")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| err_obj.to_string());
    if code == Some(429) {
        Some(AiError::RateLimited(message))
    } else {
        Some(AiError::Upstream(format!(
            "provider error{}: {message}",
            code.map(|c| format!(" ({c})")).unwrap_or_default()
        )))
    }
}

/// Result of inspecting an HTTP 429 `Retry-After` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryAfterDecision {
    /// Retry after sleeping this duration (always `<= MAX_RETRY_AFTER_SECS`).
    Wait(Duration),
    /// Upstream asked to wait longer than `MAX_RETRY_AFTER_SECS`; fail fast instead of stalling.
    TooLong,
}

/// Parses an HTTP `Retry-After` header (integer seconds) and decides whether to wait or fail fast.
pub fn parse_retry_after(headers: &HeaderMap, default_backoff: Duration) -> RetryAfterDecision {
    let Some(raw) = headers.get(RETRY_AFTER).and_then(|v| v.to_str().ok()) else {
        return RetryAfterDecision::Wait(default_backoff);
    };
    let trimmed = raw.trim();
    match trimmed.parse::<u64>() {
        Ok(secs) if secs <= MAX_RETRY_AFTER_SECS => {
            RetryAfterDecision::Wait(Duration::from_secs(secs))
        }
        Ok(_) => RetryAfterDecision::TooLong,
        Err(_) => RetryAfterDecision::Wait(default_backoff),
    }
}

/// OpenAI-compatible HTTP client targeting OpenRouter (`X-Title: Contexta`).
#[derive(Debug, Clone)]
pub struct OpenAiCompatibleProvider {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
    chat_model: String,
    embedding_model: String,
    embedding_fallback_model: Option<String>,
    transcription_model: String,
    concurrency: Arc<Semaphore>,
    last_request_at: Arc<Mutex<Option<Instant>>>,
    min_request_spacing: Duration,
    default_429_backoff: Duration,
}

impl OpenAiCompatibleProvider {
    /// Creates a new [`OpenAiCompatibleProvider`] from [`AiConfig`].
    pub fn new(config: &AiConfig) -> Result<Self, AiError> {
        let api_key = config
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .ok_or(AiError::Disabled)?
            .to_owned();

        let mut default_headers = HeaderMap::new();
        default_headers.insert("X-Title", HeaderValue::from_static("Contexta"));

        let client = reqwest::Client::builder()
            .default_headers(default_headers)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(45))
            .build()
            .map_err(|err| AiError::Upstream(format!("failed to build HTTP client: {err}")))?;

        Ok(Self {
            client,
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            api_key,
            chat_model: config.chat_model.clone(),
            embedding_model: config.embedding_model.clone(),
            embedding_fallback_model: config
                .embedding_fallback_model
                .clone()
                .filter(|m| m != &config.embedding_model),
            transcription_model: config.transcription_model.clone(),
            concurrency: Arc::new(Semaphore::new(MAX_CONCURRENT_AI_REQUESTS)),
            last_request_at: Arc::new(Mutex::new(None)),
            min_request_spacing: MIN_AI_REQUEST_SPACING,
            default_429_backoff: DEFAULT_429_BACKOFF,
        })
    }

    async fn acquire_rate_slot(&self) -> Result<OwnedSemaphorePermit, AiError> {
        let permit = Arc::clone(&self.concurrency)
            .acquire_owned()
            .await
            .map_err(|_| AiError::Upstream("AI rate-limit semaphore closed".to_owned()))?;

        let wait_duration = {
            let mut guard = self.last_request_at.lock().await;
            let now = Instant::now();
            let wait = match *guard {
                Some(prev) => {
                    let target = prev + self.min_request_spacing;
                    target.saturating_duration_since(now)
                }
                None => Duration::ZERO,
            };
            *guard = Some(now + wait);
            wait
        };

        if !wait_duration.is_zero() {
            tokio::time::sleep(wait_duration).await;
        }

        Ok(permit)
    }

    /// Executes an HTTP request builder closure under the concurrency semaphore and spacing guard,
    /// performing at most one retry with backoff on transient connect/timeout errors or HTTP 429
    /// (honoring `Retry-After` if `<= 5s`).
    async fn send_with_rate_guard<F>(
        &self,
        mut build_request: F,
    ) -> Result<reqwest::Response, AiError>
    where
        F: FnMut() -> reqwest::RequestBuilder,
    {
        for attempt in 0..=1u8 {
            let _permit = self.acquire_rate_slot().await?;
            let resp = match build_request().send().await {
                Ok(resp) => resp,
                Err(err) => {
                    if attempt == 0 && (err.is_connect() || err.is_timeout()) {
                        tracing::debug!(
                            error = %err,
                            "AI provider hit transient connect/timeout error; retrying once"
                        );
                        drop(_permit);
                        tokio::time::sleep(TRANSIENT_CONNECT_RETRY_BACKOFF).await;
                        continue;
                    }
                    return Err(AiError::Upstream(err.to_string()));
                }
            };

            if resp.status() == StatusCode::TOO_MANY_REQUESTS && attempt == 0 {
                match parse_retry_after(resp.headers(), self.default_429_backoff) {
                    RetryAfterDecision::Wait(delay) => {
                        tracing::debug!(
                            delay_ms = delay.as_millis() as u64,
                            "AI provider returned HTTP 429; retrying once after backoff"
                        );
                        drop(_permit);
                        if !delay.is_zero() {
                            tokio::time::sleep(delay).await;
                        }
                        continue;
                    }
                    RetryAfterDecision::TooLong => {
                        return Err(Self::map_error_response(resp).await);
                    }
                }
            }

            return Ok(resp);
        }

        Err(AiError::RateLimited(
            "rate limit retries exhausted".to_owned(),
        ))
    }

    fn endpoint(&self, suffix: &str) -> String {
        format!("{}/{}", self.base_url, suffix.trim_start_matches('/'))
    }

    async fn map_error_response(resp: reqwest::Response) -> AiError {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let summary = if body.trim().is_empty() {
            status
                .canonical_reason()
                .unwrap_or("upstream error")
                .to_owned()
        } else {
            body.chars().take(300).collect()
        };

        if status == StatusCode::TOO_MANY_REQUESTS {
            AiError::RateLimited(summary)
        } else {
            AiError::Upstream(format!("HTTP {}: {summary}", status.as_u16()))
        }
    }

    async fn chat_completion(
        &self,
        system: &str,
        user: &str,
        json_mode: bool,
    ) -> Result<String, AiError> {
        #[derive(Serialize)]
        struct ChatMessage<'a> {
            role: &'a str,
            content: &'a str,
        }

        #[derive(Serialize)]
        struct ResponseFormat<'a> {
            #[serde(rename = "type")]
            kind: &'a str,
        }

        #[derive(Serialize)]
        struct ReasoningConfig {
            enabled: bool,
        }

        #[derive(Serialize)]
        struct ChatRequest<'a> {
            model: &'a str,
            messages: [ChatMessage<'a>; 2],
            #[serde(skip_serializing_if = "Option::is_none")]
            temperature: Option<f32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            response_format: Option<ResponseFormat<'a>>,
            #[serde(skip_serializing_if = "Option::is_none")]
            reasoning: Option<ReasoningConfig>,
        }

        #[derive(Deserialize)]
        struct ChatResponse {
            choices: Vec<ChatChoice>,
        }

        #[derive(Deserialize)]
        struct ChatChoice {
            message: ChatChoiceMessage,
        }

        #[derive(Deserialize)]
        struct ChatChoiceMessage {
            content: Option<String>,
        }

        let is_openrouter = self.base_url.to_ascii_lowercase().contains("openrouter.ai");
        let payload = ChatRequest {
            model: &self.chat_model,
            messages: [
                ChatMessage {
                    role: "system",
                    content: system,
                },
                ChatMessage {
                    role: "user",
                    content: user,
                },
            ],
            temperature: json_mode.then_some(0.25),
            response_format: json_mode.then_some(ResponseFormat {
                kind: "json_object",
            }),
            // Disable verbose chain-of-thought reasoning on OpenRouter reasoning models
            // (e.g., nvidia/nemotron-3.5-lightning:free) so real-time chat tasks finish in ~1s.
            reasoning: is_openrouter.then_some(ReasoningConfig { enabled: false }),
        };

        let url = self.endpoint("chat/completions");
        let auth_header = format!("Bearer {}", self.api_key);
        let resp = self
            .send_with_rate_guard(|| {
                self.client
                    .post(&url)
                    .header(AUTHORIZATION, &auth_header)
                    .json(&payload)
            })
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error_response(resp).await);
        }

        let raw_body = resp.text().await.map_err(|err| {
            AiError::Upstream(format!("failed reading chat response body: {err}"))
        })?;

        if let Some(embedded_err) = extract_embedded_error(&raw_body) {
            return Err(embedded_err);
        }

        let parsed: ChatResponse = serde_json::from_str(&raw_body)
            .map_err(|err| AiError::InvalidResponse(format!("invalid chat response: {err}")))?;

        let content = parsed
            .choices
            .into_iter()
            .next()
            .and_then(|c| c.message.content)
            .map(|s| strip_thinking_tags(&s))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AiError::InvalidResponse("empty chat completion content".to_owned()))?;

        Ok(content)
    }
    async fn embed_with_model(&self, model: &str, text: &str) -> Result<Vec<f32>, AiError> {
        #[derive(Serialize)]
        struct EmbedRequest<'a> {
            model: &'a str,
            input: &'a str,
            dimensions: usize,
        }

        #[derive(Deserialize)]
        struct EmbedResponse {
            data: Vec<EmbedData>,
        }

        #[derive(Deserialize)]
        struct EmbedData {
            embedding: Vec<f32>,
        }

        let url = self.endpoint("embeddings");
        let auth_header = format!("Bearer {}", self.api_key);
        let payload = EmbedRequest {
            model,
            input: text,
            dimensions: EMBEDDING_DIM,
        };
        let resp = self
            .send_with_rate_guard(|| {
                self.client
                    .post(&url)
                    .header(AUTHORIZATION, &auth_header)
                    .json(&payload)
            })
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error_response(resp).await);
        }

        let raw_body = resp.text().await.map_err(|err| {
            AiError::Upstream(format!("failed reading embeddings response body: {err}"))
        })?;

        if let Some(embedded_err) = extract_embedded_error(&raw_body) {
            return Err(embedded_err);
        }

        let parsed: EmbedResponse = serde_json::from_str(&raw_body).map_err(|err| {
            AiError::InvalidResponse(format!("invalid embeddings response: {err}"))
        })?;

        let raw = parsed
            .data
            .into_iter()
            .next()
            .map(|d| d.embedding)
            .ok_or_else(|| AiError::InvalidResponse("missing embedding data entry".to_owned()))?;

        normalize_embedding(raw)
    }

    async fn embed_batch_with_model(
        &self,
        model: &str,
        texts: &[String],
    ) -> Result<Vec<Vec<f32>>, AiError> {
        #[derive(Serialize)]
        struct BatchEmbedRequest<'a> {
            model: &'a str,
            input: &'a [String],
            dimensions: usize,
        }

        #[derive(Deserialize)]
        struct BatchEmbedResponse {
            data: Vec<BatchEmbedData>,
        }

        #[derive(Deserialize)]
        struct BatchEmbedData {
            #[serde(default)]
            index: Option<usize>,
            embedding: Vec<f32>,
        }

        let url = self.endpoint("embeddings");
        let auth_header = format!("Bearer {}", self.api_key);
        let payload = BatchEmbedRequest {
            model,
            input: texts,
            dimensions: EMBEDDING_DIM,
        };

        let resp = self
            .send_with_rate_guard(|| {
                self.client
                    .post(&url)
                    .header(AUTHORIZATION, &auth_header)
                    .json(&payload)
            })
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error_response(resp).await);
        }

        let raw_body = resp.text().await.map_err(|err| {
            AiError::Upstream(format!("failed reading batch embeddings body: {err}"))
        })?;

        if let Some(embedded_err) = extract_embedded_error(&raw_body) {
            return Err(embedded_err);
        }

        let mut parsed: BatchEmbedResponse = serde_json::from_str(&raw_body).map_err(|err| {
            AiError::InvalidResponse(format!("invalid batch embeddings response: {err}"))
        })?;

        if parsed.data.len() != texts.len() {
            return Err(AiError::InvalidResponse(format!(
                "batch embeddings count mismatch: expected {}, got {}",
                texts.len(),
                parsed.data.len()
            )));
        }

        if parsed.data.iter().all(|d| d.index.is_some()) {
            parsed.data.sort_by_key(|d| d.index.unwrap_or(0));
        }

        parsed
            .data
            .into_iter()
            .map(|d| normalize_embedding(d.embedding))
            .collect()
    }
}

#[async_trait]
impl EmbeddingProvider for OpenAiCompatibleProvider {
    async fn embed(&self, text: &str) -> Result<Vec<f32>, AiError> {
        match self.embed_with_model(&self.embedding_model, text).await {
            Ok(vec) => Ok(vec),
            Err(err) => {
                if is_embedding_fallback_trigger(&err) {
                    if let Some(ref fallback_model) = self.embedding_fallback_model {
                        tracing::warn!(
                            primary_model = %self.embedding_model,
                            fallback_model = %fallback_model,
                            error = %err,
                            "primary embedding model failed; retrying with fallback embedding model"
                        );
                        return self.embed_with_model(fallback_model, text).await;
                    }
                }
                Err(err)
            }
        }
    }

    async fn embed_batch(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, AiError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        if texts.len() == 1 {
            return Ok(vec![self.embed(&texts[0]).await?]);
        }

        let primary_attempt = self
            .embed_batch_with_model(&self.embedding_model, texts)
            .await;

        match primary_attempt {
            Ok(vectors) => Ok(vectors),
            Err(AiError::Disabled) => Err(AiError::Disabled),
            Err(err) => {
                // If a fallback embedding model is configured and the primary hit DEGRADED/5xx/network/429,
                // immediately try the fallback model in batch mode (then single-input fallback on that model).
                if is_embedding_fallback_trigger(&err) {
                    if let Some(ref fallback_model) = self.embedding_fallback_model {
                        tracing::warn!(
                            primary_model = %self.embedding_model,
                            fallback_model = %fallback_model,
                            error = %err,
                            "primary batch embeddings failed; retrying with fallback embedding model"
                        );
                        match self.embed_batch_with_model(fallback_model, texts).await {
                            Ok(vectors) => return Ok(vectors),
                            Err(fb_err)
                                if !is_degraded_error(&fb_err)
                                    && !matches!(fb_err, AiError::RateLimited(_)) =>
                            {
                                let mut single = Vec::with_capacity(texts.len());
                                for text in texts {
                                    single.push(self.embed_with_model(fallback_model, text).await?);
                                }
                                return Ok(single);
                            }
                            Err(fb_err) => return Err(fb_err),
                        }
                    }
                }

                // Do not fan out N redundant requests against an already DEGRADED or rate-limited model.
                if is_degraded_error(&err) || matches!(err, AiError::RateLimited(_)) {
                    return Err(err);
                }

                tracing::debug!(error = %err, "batch embeddings failed; falling back to single-input calls");
                let mut fallback = Vec::with_capacity(texts.len());
                for text in texts {
                    fallback.push(self.embed_with_model(&self.embedding_model, text).await?);
                }
                Ok(fallback)
            }
        }
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatibleProvider {
    async fn complete_json(&self, system: &str, user: &str) -> Result<Value, AiError> {
        let raw = self.chat_completion(system, user, true).await?;
        let cleaned = strip_json_fences(&raw);
        serde_json::from_str::<Value>(cleaned).map_err(|err| {
            AiError::InvalidResponse(format!("failed to parse LLM JSON output: {err}"))
        })
    }

    async fn complete_text(&self, system: &str, user: &str) -> Result<String, AiError> {
        self.chat_completion(system, user, false).await
    }
}

#[async_trait]
impl TranscriptionProvider for OpenAiCompatibleProvider {
    async fn transcribe(
        &self,
        audio_bytes: Vec<u8>,
        filename: &str,
        mime: &str,
    ) -> Result<String, AiError> {
        #[derive(Deserialize)]
        struct TranscribeResponse {
            text: String,
        }

        // Validate MIME type once before attempting HTTP calls.
        let _ = Part::bytes(Vec::new())
            .mime_str(mime)
            .map_err(|err| AiError::InvalidResponse(format!("invalid audio mime type: {err}")))?;

        let url = self.endpoint("audio/transcriptions");
        let auth_header = format!("Bearer {}", self.api_key);
        let resp = self
            .send_with_rate_guard(|| {
                let file_part = Part::bytes(audio_bytes.clone())
                    .file_name(filename.to_owned())
                    .mime_str(mime)
                    .expect("mime validated above");
                let form = Form::new()
                    .part("file", file_part)
                    .text("model", self.transcription_model.clone());
                self.client
                    .post(&url)
                    .header(AUTHORIZATION, &auth_header)
                    .multipart(form)
            })
            .await?;

        if !resp.status().is_success() {
            return Err(Self::map_error_response(resp).await);
        }

        let parsed: TranscribeResponse = resp.json().await.map_err(|err| {
            AiError::InvalidResponse(format!("invalid transcription response: {err}"))
        })?;

        Ok(parsed.text.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use axum::extract::Multipart;
    use axum::http::HeaderMap as AxumHeaderMap;
    use axum::routing::post;
    use axum::{Json, Router};
    use serde_json::json;
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn normalize_embedding_truncates_matryoshka_and_unit_normalizes() {
        let mut raw = vec![0.0f32; 2048];
        raw[0] = 3.0;
        raw[1] = 4.0;
        raw[500] = 999.0; // beyond EMBEDDING_DIM, must be truncated away

        let normalized = normalize_embedding(raw).expect("normalize 2048-dim vector");
        assert_eq!(normalized.len(), EMBEDDING_DIM);
        assert!((normalized[0] - 0.6).abs() < 1e-5);
        assert!((normalized[1] - 0.8).abs() < 1e-5);

        let norm: f32 = normalized.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
    }

    #[test]
    fn normalize_embedding_rejects_short_and_zero_vectors() {
        assert_eq!(
            normalize_embedding(vec![1.0; EMBEDDING_DIM - 1]),
            Err(AiError::InvalidDimension {
                expected: EMBEDDING_DIM,
                actual: EMBEDDING_DIM - 1,
            })
        );
        assert!(matches!(
            normalize_embedding(vec![0.0; EMBEDDING_DIM]),
            Err(AiError::InvalidResponse(_))
        ));
    }

    #[test]
    fn strip_json_fences_handles_markdown_variants() {
        assert_eq!(
            strip_json_fences("```json\n{\"ok\": true}\n```"),
            "{\"ok\": true}"
        );
        assert_eq!(strip_json_fences("```\n[1, 2, 3]\n```"), "[1, 2, 3]");
        assert_eq!(strip_json_fences("  {\"plain\": 42}  "), "{\"plain\": 42}");
        assert_eq!(
            strip_json_fences("Here is the JSON:\n```json\n{\"a\":1}\n```"),
            "{\"a\":1}"
        );
    }

    #[test]
    fn strip_thinking_tags_removes_reasoning_blocks() {
        assert_eq!(
            strip_thinking_tags("<think>step 1\nstep 2</think>\n{\"ok\": true}"),
            "{\"ok\": true}"
        );
        assert_eq!(
            strip_thinking_tags("  <think>first</think>Title<think>trailing"),
            "Title"
        );
        assert_eq!(strip_thinking_tags("Plain response"), "Plain response");
    }

    #[test]
    fn extract_embedded_error_maps_openrouter_http_200_errors() {
        assert!(matches!(
            extract_embedded_error(r#"{"error":{"code":429,"message":"rate limited upstream"}}"#),
            Some(AiError::RateLimited(_))
        ));
        assert!(matches!(
            extract_embedded_error(r#"{"error":{"code":502,"message":"provider timeout"}}"#),
            Some(AiError::Upstream(_))
        ));
        assert!(extract_embedded_error(r#"{"choices":[{"message":{"content":"ok"}}]}"#).is_none());
    }

    #[tokio::test]
    async fn openai_provider_handles_reasoning_tags_and_embedded_200_errors() {
        let app = Router::new().route(
            "/chat/completions",
            post(|Json(body): Json<Value>| async move {
                let user_msg = body["messages"][1]["content"].as_str().unwrap_or_default();
                if user_msg == "embedded_rate_limit" {
                    return Json(json!({
                        "error": { "code": 429, "message": "upstream free tier busy" }
                    }));
                }
                Json(json!({
                    "choices": [{
                        "message": {
                            "content": "<think>Analyzing request...</think>\n```json\n{\"is_suspicious\": true, \"severity\": \"high\"}\n```",
                            "reasoning": "extra openrouter reasoning field"
                        }
                    }]
                }))
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let cfg = AiConfig {
            enabled: true,
            base_url: format!("http://{addr}"),
            api_key: Some("sk-test-key".to_owned()),
            ..AiConfig::default()
        };
        let provider = OpenAiCompatibleProvider::new(&cfg).expect("provider");

        let parsed = provider
            .complete_json("system", "normal")
            .await
            .expect("strip thinking tags and parse json");
        assert_eq!(parsed["is_suspicious"], json!(true));
        assert_eq!(parsed["severity"], json!("high"));

        let err = provider
            .complete_json("system", "embedded_rate_limit")
            .await
            .expect_err("embedded 429 should map to RateLimited");
        assert!(matches!(err, AiError::RateLimited(_)));

        server.abort();
    }

    #[tokio::test]
    async fn openai_provider_handles_embeddings_chat_transcription_and_error_codes() {
        let app = Router::new()
            .route(
                "/embeddings",
                post(
                    |headers: AxumHeaderMap, Json(body): Json<Value>| async move {
                        assert_eq!(
                            headers.get("X-Title").and_then(|v| v.to_str().ok()),
                            Some("Contexta")
                        );
                        assert_eq!(
                            headers.get("authorization").and_then(|v| v.to_str().ok()),
                            Some("Bearer sk-test-key")
                        );
                        assert_eq!(body["dimensions"], json!(EMBEDDING_DIM));
                        let input = body["input"].as_str().unwrap_or_default();
                        if input == "rate_limit" {
                            return (
                                StatusCode::TOO_MANY_REQUESTS,
                                Json(json!({"error": "slow"})),
                            );
                        }
                        if input == "server_error" {
                            return (
                                StatusCode::SERVICE_UNAVAILABLE,
                                Json(json!({"error": "down"})),
                            );
                        }
                        let mut vec = vec![0.0f32; 1024];
                        vec[0] = 3.0;
                        vec[1] = 4.0;
                        (
                            StatusCode::OK,
                            Json(json!({ "data": [{ "embedding": vec }] })),
                        )
                    },
                ),
            )
            .route(
                "/chat/completions",
                post(
                    |headers: AxumHeaderMap, Json(body): Json<Value>| async move {
                        assert_eq!(
                            headers.get("X-Title").and_then(|v| v.to_str().ok()),
                            Some("Contexta")
                        );
                        let content = if body.get("response_format").is_some() {
                            "```json\n{\"should_reply\": true, \"reply\": \"On my way!\"}\n```"
                        } else {
                            "Concise Topic Title"
                        };
                        Json(json!({
                            "choices": [{
                                "message": { "content": content }
                            }]
                        }))
                    },
                ),
            )
            .route(
                "/audio/transcriptions",
                post(|headers: AxumHeaderMap, mut mp: Multipart| async move {
                    assert_eq!(
                        headers.get("X-Title").and_then(|v| v.to_str().ok()),
                        Some("Contexta")
                    );
                    let mut saw_file = false;
                    let mut saw_model = false;
                    while let Some(field) = mp.next_field().await.unwrap() {
                        match field.name() {
                            Some("file") => {
                                saw_file = !field.bytes().await.unwrap().is_empty();
                            }
                            Some("model") => {
                                saw_model = field.text().await.unwrap()
                                    == "fish-audio/transcribe-2-pro:free";
                            }
                            _ => {}
                        }
                    }
                    assert!(saw_file && saw_model);
                    Json(json!({ "text": "  Meeting moved to Friday at 3pm  " }))
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let cfg = AiConfig {
            enabled: true,
            base_url: format!("http://{addr}"),
            api_key: Some("sk-test-key".to_owned()),
            ..AiConfig::default()
        };
        let provider = OpenAiCompatibleProvider::new(&cfg).expect("provider");

        // Embeddings (Matryoshka 1024 -> 384 normalized)
        let emb = provider.embed("hello world").await.expect("embed");
        assert_eq!(emb.len(), EMBEDDING_DIM);
        assert!((emb[0] - 0.6).abs() < 1e-5);

        // Rate limit 429 & 503 mapped gracefully
        assert!(matches!(
            provider.embed("rate_limit").await,
            Err(AiError::RateLimited(_))
        ));
        assert!(matches!(
            provider.embed("server_error").await,
            Err(AiError::Upstream(_))
        ));

        // Chat completions (JSON with markdown fences + plain text)
        let json_val = provider
            .complete_json("system", "user")
            .await
            .expect("complete_json");
        assert_eq!(json_val["should_reply"], json!(true));
        assert_eq!(json_val["reply"], json!("On my way!"));

        let text = provider
            .complete_text("system", "user")
            .await
            .expect("complete_text");
        assert_eq!(text, "Concise Topic Title");

        // Audio transcription
        let transcript = provider
            .transcribe(b"ogg-bytes".to_vec(), "note.ogg", "audio/ogg")
            .await
            .expect("transcribe");
        assert_eq!(transcript, "Meeting moved to Friday at 3pm");

        server.abort();
    }

    #[test]
    fn parse_retry_after_honors_short_delays_and_fails_fast_above_5s() {
        let default = Duration::from_secs(1);
        let empty = HeaderMap::new();
        assert_eq!(
            parse_retry_after(&empty, default),
            RetryAfterDecision::Wait(default)
        );

        let mut short = HeaderMap::new();
        short.insert(RETRY_AFTER, HeaderValue::from_static("3"));
        assert_eq!(
            parse_retry_after(&short, default),
            RetryAfterDecision::Wait(Duration::from_secs(3))
        );

        let mut boundary = HeaderMap::new();
        boundary.insert(RETRY_AFTER, HeaderValue::from_static("5"));
        assert_eq!(
            parse_retry_after(&boundary, default),
            RetryAfterDecision::Wait(Duration::from_secs(5))
        );

        let mut too_long = HeaderMap::new();
        too_long.insert(RETRY_AFTER, HeaderValue::from_static("60"));
        assert_eq!(
            parse_retry_after(&too_long, default),
            RetryAfterDecision::TooLong
        );
    }

    #[tokio::test]
    async fn openai_provider_retries_once_on_429_and_fails_fast_when_retry_after_exceeds_5s() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_clone = Arc::clone(&attempts);

        let app = Router::new().route(
            "/chat/completions",
            post(move |Json(body): Json<Value>| {
                let counter = Arc::clone(&attempts_clone);
                async move {
                    let user_msg = body["messages"][1]["content"].as_str().unwrap_or_default();
                    if user_msg == "retry_after_long" {
                        let mut headers = AxumHeaderMap::new();
                        headers.insert(RETRY_AFTER, HeaderValue::from_static("60"));
                        return (
                            StatusCode::TOO_MANY_REQUESTS,
                            headers,
                            Json(json!({"error": "rate limited for 60s"})),
                        );
                    }
                    let n = counter.fetch_add(1, Ordering::SeqCst);
                    if n == 0 {
                        let mut headers = AxumHeaderMap::new();
                        headers.insert(RETRY_AFTER, HeaderValue::from_static("0"));
                        return (
                            StatusCode::TOO_MANY_REQUESTS,
                            headers,
                            Json(json!({"error": "brief 429"})),
                        );
                    }
                    (
                        StatusCode::OK,
                        AxumHeaderMap::new(),
                        Json(json!({
                            "choices": [{ "message": { "content": "Recovered after retry" } }]
                        })),
                    )
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let cfg = AiConfig {
            enabled: true,
            base_url: format!("http://{addr}"),
            api_key: Some("sk-test-key".to_owned()),
            ..AiConfig::default()
        };
        let provider = OpenAiCompatibleProvider::new(&cfg).expect("provider");

        // Transient 429 with Retry-After: 0 retries once and succeeds
        let ok = provider
            .complete_text("sys", "transient_429")
            .await
            .expect("should recover on single retry");
        assert_eq!(ok, "Recovered after retry");
        assert_eq!(attempts.load(Ordering::SeqCst), 2);

        // Long Retry-After (> 5s) returns RateLimited immediately without sleeping 60s
        let start = Instant::now();
        let err = provider
            .complete_text("sys", "retry_after_long")
            .await
            .expect_err("should fail fast on Retry-After: 60");
        assert!(matches!(err, AiError::RateLimited(_)));
        assert!(start.elapsed() < Duration::from_secs(2));

        server.abort();
    }

    #[tokio::test]
    async fn embedding_falls_back_to_secondary_model_on_degraded_400() {
        let seen_models = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let seen_clone = Arc::clone(&seen_models);

        let app = Router::new().route(
            "/embeddings",
            post(move |Json(body): Json<Value>| {
                let seen = Arc::clone(&seen_clone);
                async move {
                    let model = body["model"].as_str().unwrap_or_default().to_owned();
                    seen.lock().unwrap().push(model.clone());
                    if model == "primary-embed" {
                        return (
                            StatusCode::BAD_REQUEST,
                            Json(json!({
                                "error": {
                                    "message": "Provider returned error: DEGRADED",
                                    "code": 400
                                }
                            })),
                        );
                    }
                    let count = body["input"].as_array().map(|a| a.len()).unwrap_or(1);
                    let mut vec = vec![0.0_f32; EMBEDDING_DIM];
                    vec[0] = 3.0;
                    vec[1] = 4.0;
                    let data: Vec<Value> = (0..count)
                        .map(|idx| json!({ "index": idx, "embedding": vec }))
                        .collect();
                    (StatusCode::OK, Json(json!({ "data": data })))
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let cfg = AiConfig {
            enabled: true,
            base_url: format!("http://{addr}"),
            api_key: Some("sk-test-key".to_owned()),
            embedding_model: "primary-embed".to_owned(),
            embedding_fallback_model: Some("fallback-embed".to_owned()),
            ..AiConfig::default()
        };
        let provider = OpenAiCompatibleProvider::new(&cfg).expect("provider");

        // Single embed fallback
        let single = provider
            .embed("привет мир")
            .await
            .expect("single embed should succeed via fallback model");
        assert_eq!(single.len(), EMBEDDING_DIM);
        assert!((single[0] - 0.6).abs() < 1e-5);

        // Batch embed fallback
        let batch = provider
            .embed_batch(&["сообщение 1".to_owned(), "сообщение 2".to_owned()])
            .await
            .expect("batch embed should succeed via fallback model");
        assert_eq!(batch.len(), 2);

        let models = seen_models.lock().unwrap().clone();
        assert_eq!(
            models,
            vec![
                "primary-embed",
                "fallback-embed",
                "primary-embed",
                "fallback-embed"
            ]
        );

        server.abort();
    }
}
