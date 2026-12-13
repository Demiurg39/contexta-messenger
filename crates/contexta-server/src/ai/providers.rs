//! No-op fallback provider (for running without API keys) and deterministic `MockAiProvider` for tests.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::ai::openai::normalize_embedding;
use crate::ai::traits::{AiError, EmbeddingProvider, LlmProvider, TranscriptionProvider};
use crate::ai::EMBEDDING_DIM;

/// Fallback AI provider returned when `AI_ENABLED=false` or `AI_API_KEY` is missing.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopAiProvider;

#[async_trait]
impl EmbeddingProvider for NoopAiProvider {
    async fn embed(&self, _text: &str) -> Result<Vec<f32>, AiError> {
        Err(AiError::Disabled)
    }
}

#[async_trait]
impl LlmProvider for NoopAiProvider {
    async fn complete_json(&self, _system: &str, _user: &str) -> Result<Value, AiError> {
        Err(AiError::Disabled)
    }

    async fn complete_text(&self, _system: &str, _user: &str) -> Result<String, AiError> {
        Err(AiError::Disabled)
    }
}

#[async_trait]
impl TranscriptionProvider for NoopAiProvider {
    async fn transcribe(
        &self,
        _audio_bytes: Vec<u8>,
        _filename: &str,
        _mime: &str,
    ) -> Result<String, AiError> {
        Err(AiError::Disabled)
    }
}

/// Deterministic mock AI provider for unit and live-DB integration tests.
///
/// Supports configurable topic-keyword orthogonal embeddings, deterministic JSON/text responses
/// keyed by prompt substring, and configurable voice transcription output.
#[derive(Debug, Clone)]
pub struct MockAiProvider {
    topic_axes: Arc<Mutex<HashMap<String, usize>>>,
    json_rules: Arc<Mutex<Vec<(String, Value)>>>,
    text_rules: Arc<Mutex<Vec<(String, String)>>>,
    default_transcript: Arc<Mutex<String>>,
}

impl Default for MockAiProvider {
    fn default() -> Self {
        Self {
            topic_axes: Arc::new(Mutex::new(HashMap::new())),
            json_rules: Arc::new(Mutex::new(Vec::new())),
            text_rules: Arc::new(Mutex::new(Vec::new())),
            default_transcript: Arc::new(Mutex::new("Mock voice transcript".to_owned())),
        }
    }
}

impl MockAiProvider {
    /// Creates a new [`MockAiProvider`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Maps a lowercase keyword to a specific orthogonal basis axis `axis % EMBEDDING_DIM`
    /// so texts containing the same keyword share high cosine similarity while distinct axes are orthogonal.
    pub fn with_topic_axis(self, keyword: &str, axis: usize) -> Self {
        self.topic_axes
            .lock()
            .expect("lock topic_axes")
            .insert(keyword.to_ascii_lowercase(), axis % EMBEDDING_DIM);
        self
    }

    /// Registers a deterministic JSON response whenever `system` or `user` contains `needle`.
    pub fn with_json_response(self, needle: &str, response: Value) -> Self {
        self.json_rules
            .lock()
            .expect("lock json_rules")
            .push((needle.to_ascii_lowercase(), response));
        self
    }

    /// Registers a deterministic plain-text response whenever `system` or `user` contains `needle`.
    pub fn with_text_response(self, needle: &str, response: &str) -> Self {
        self.text_rules
            .lock()
            .expect("lock text_rules")
            .push((needle.to_ascii_lowercase(), response.to_owned()));
        self
    }

    /// Sets the transcript returned by [`TranscriptionProvider::transcribe`].
    pub fn with_transcript(self, transcript: &str) -> Self {
        *self.default_transcript.lock().expect("lock transcript") = transcript.to_owned();
        self
    }
}

#[async_trait]
impl EmbeddingProvider for MockAiProvider {
    async fn embed(&self, text: &str) -> Result<Vec<f32>, AiError> {
        let lower = text.to_ascii_lowercase();
        let mut vec = vec![0.0f32; EMBEDDING_DIM];

        let axes = self.topic_axes.lock().expect("lock topic_axes");
        let mut matched_any = false;
        for (kw, &axis) in axes.iter() {
            if lower.contains(kw) {
                vec[axis] += 10.0;
                matched_any = true;
            }
        }
        drop(axes);

        // Deterministic token hash fallback when no configured keyword matched.
        if !matched_any {
            for word in lower.split_whitespace() {
                let mut hash: usize = 5381;
                for b in word.bytes() {
                    hash = hash.wrapping_mul(33).wrapping_add(usize::from(b));
                }
                vec[hash % EMBEDDING_DIM] += 1.0;
            }
            if vec.iter().all(|&v| v == 0.0) {
                vec[0] = 1.0;
            }
        }

        normalize_embedding(vec)
    }
}

#[async_trait]
impl LlmProvider for MockAiProvider {
    async fn complete_json(&self, system: &str, user: &str) -> Result<Value, AiError> {
        let combined = format!("{system}\n{user}").to_ascii_lowercase();
        let rules = self.json_rules.lock().expect("lock json_rules");
        for (needle, val) in rules.iter() {
            if combined.contains(needle) {
                return Ok(val.clone());
            }
        }
        Ok(json!({}))
    }

    async fn complete_text(&self, system: &str, user: &str) -> Result<String, AiError> {
        let combined = format!("{system}\n{user}").to_ascii_lowercase();
        let rules = self.text_rules.lock().expect("lock text_rules");
        for (needle, val) in rules.iter() {
            if combined.contains(needle) {
                return Ok(val.clone());
            }
        }
        let fallback = user
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ");
        Ok(if fallback.is_empty() {
            "General Topic".to_owned()
        } else {
            fallback
        })
    }
}

#[async_trait]
impl TranscriptionProvider for MockAiProvider {
    async fn transcribe(
        &self,
        _audio_bytes: Vec<u8>,
        _filename: &str,
        _mime: &str,
    ) -> Result<String, AiError> {
        Ok(self
            .default_transcript
            .lock()
            .expect("lock transcript")
            .clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn noop_provider_returns_disabled() {
        let noop = NoopAiProvider;
        assert_eq!(noop.embed("hi").await, Err(AiError::Disabled));
        assert_eq!(noop.complete_text("s", "u").await, Err(AiError::Disabled));
        assert_eq!(noop.complete_json("s", "u").await, Err(AiError::Disabled));
        assert_eq!(
            noop.transcribe(vec![1], "a.ogg", "audio/ogg").await,
            Err(AiError::Disabled)
        );
    }

    #[tokio::test]
    async fn mock_provider_produces_orthogonal_topic_embeddings() {
        let mock = MockAiProvider::new()
            .with_topic_axis("budget", 0)
            .with_topic_axis("vacation", 1);

        let a = mock.embed("Q4 budget review").await.unwrap();
        let b = mock.embed("approve budget now").await.unwrap();
        let c = mock.embed("summer vacation flight").await.unwrap();

        let sim_ab: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        let sim_ac: f32 = a.iter().zip(&c).map(|(x, y)| x * y).sum();
        assert!(sim_ab > 0.99);
        assert!(sim_ac.abs() < 1e-5);
    }
}
