//! Proactive AI engine traits, OpenAI-compatible client, and background worker pipeline.

pub mod antifraud;
pub mod decisions;
pub mod memory;
pub mod openai;
pub mod providers;
pub mod session;
pub mod threading;
pub mod traits;
pub mod transcription;
pub mod twin;
pub mod worker;

use std::sync::Arc;

use crate::ai::decisions::{DecisionGate, NoopDecisionGate, OpenRouterDecisionClient};
use crate::ai::openai::OpenAiCompatibleProvider;
use crate::ai::providers::NoopAiProvider;
use crate::ai::traits::{EmbeddingProvider, LlmProvider, TranscriptionProvider};
use crate::config::AiConfig;

/// Fixed embedding vector dimension matching the PostgreSQL `vector(384)` schema.
pub const EMBEDDING_DIM: usize = 384;

/// Bundled AI provider trait objects and configuration injected into [`crate::state::AppState`].
#[derive(Clone)]
pub struct AiServices {
    pub embeddings: Arc<dyn EmbeddingProvider>,
    pub llm: Arc<dyn LlmProvider>,
    pub transcription: Arc<dyn TranscriptionProvider>,
    pub decisions: Arc<dyn DecisionGate>,
    pub config: AiConfig,
}

impl AiServices {
    /// Constructs [`AiServices`] from explicit trait implementations (ideal for testing/DI).
    pub fn new(
        embeddings: Arc<dyn EmbeddingProvider>,
        llm: Arc<dyn LlmProvider>,
        transcription: Arc<dyn TranscriptionProvider>,
        config: AiConfig,
    ) -> Self {
        Self {
            embeddings,
            llm,
            transcription,
            decisions: Arc::new(NoopDecisionGate),
            config,
        }
    }

    /// Attaches an explicit [`DecisionGate`] implementation (useful for tests or custom gates).
    pub fn with_decision_gate(mut self, decisions: Arc<dyn DecisionGate>) -> Self {
        self.decisions = decisions;
        self
    }

    /// Returns a no-op AI bundle used when `AI_ENABLED=false` or `AI_API_KEY` is absent.
    pub fn noop(config: AiConfig) -> Self {
        let noop = Arc::new(NoopAiProvider);
        Self {
            embeddings: noop.clone(),
            llm: noop.clone(),
            transcription: noop,
            decisions: Arc::new(NoopDecisionGate),
            config,
        }
    }

    /// Instantiates [`OpenAiCompatibleProvider`] when `config.is_active()`, otherwise falls back
    /// cleanly to [`NoopAiProvider`]. Also wires [`OpenRouterDecisionClient`] when
    /// `AI_DECISION_MODEL` is configured.
    pub fn from_config(config: AiConfig) -> Self {
        if !config.is_active() {
            tracing::info!("AI engine disabled or AI_API_KEY missing; using NoopAiProvider");
            return Self::noop(config);
        }

        let decisions: Arc<dyn DecisionGate> = match OpenRouterDecisionClient::from_config(&config)
        {
            Ok(Some(client)) => {
                tracing::info!(
                    decision_model = ?config.decision_model,
                    "System-1 DecisionGate initialized with OpenRouterDecisionClient"
                );
                Arc::new(client)
            }
            Ok(None) => Arc::new(NoopDecisionGate),
            Err(err) => {
                tracing::warn!(error = %err, "Failed to initialize OpenRouterDecisionClient; using NoopDecisionGate");
                Arc::new(NoopDecisionGate)
            }
        };

        match OpenAiCompatibleProvider::new(&config) {
            Ok(provider) => {
                let shared = Arc::new(provider);
                tracing::info!(
                    base_url = %config.base_url,
                    chat_model = %config.chat_model,
                    decision_model = ?config.decision_model,
                    embedding_model = %config.embedding_model,
                    transcription_model = %config.transcription_model,
                    "AI engine initialized with OpenAiCompatibleProvider"
                );
                Self {
                    embeddings: shared.clone(),
                    llm: shared.clone(),
                    transcription: shared,
                    decisions,
                    config,
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "Failed to initialize OpenAiCompatibleProvider; falling back to NoopAiProvider");
                Self::noop(config)
            }
        }
    }
}
