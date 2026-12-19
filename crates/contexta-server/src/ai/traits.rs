//! Async AI provider traits keeping all external model integrations behind clean boundaries.

use async_trait::async_trait;
use serde_json::Value;
use thiserror::Error;

/// Errors returned by AI provider implementations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AiError {
    /// AI functionality is disabled (for example, `NoopAiProvider` is active).
    #[error("AI provider is disabled")]
    Disabled,
    /// Upstream AI provider returned HTTP 429 rate limiting.
    #[error("AI provider rate limited: {0}")]
    RateLimited(String),
    /// Upstream HTTP/network failure or 5xx error.
    #[error("AI upstream error: {0}")]
    Upstream(String),
    /// Upstream returned malformed or unparseable output.
    #[error("invalid AI response: {0}")]
    InvalidResponse(String),
    /// Embedding response contained fewer dimensions than required.
    #[error("embedding dimension too short: expected at least {expected}, got {actual}")]
    InvalidDimension { expected: usize, actual: usize },
}

/// Generates fixed-dimension L2-normalized text embeddings.
#[async_trait]
pub trait EmbeddingProvider: Send + Sync {
    /// Embeds `text` into a unit-normalized [`super::EMBEDDING_DIM`]-element vector.
    async fn embed(&self, text: &str) -> Result<Vec<f32>, AiError>;

    /// Embeds a batch of texts in order, defaulting to sequential single-input calls.
    async fn embed_batch(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, AiError> {
        let mut results = Vec::with_capacity(texts.len());
        for text in texts {
            results.push(self.embed(text).await?);
        }
        Ok(results)
    }
}

/// Executes structured JSON and free-form text chat completions.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Prompts the LLM for a strict JSON response and parses it into [`serde_json::Value`].
    async fn complete_json(&self, system: &str, user: &str) -> Result<Value, AiError>;

    /// Prompts the LLM for a plain text completion.
    async fn complete_text(&self, system: &str, user: &str) -> Result<String, AiError>;
}

/// Transcribes raw voice/audio bytes into text.
#[async_trait]
pub trait TranscriptionProvider: Send + Sync {
    /// Transcribes `audio_bytes` with the supplied `filename` and `mime` content type.
    async fn transcribe(
        &self,
        audio_bytes: Vec<u8>,
        filename: &str,
        mime: &str,
    ) -> Result<String, AiError>;
}
