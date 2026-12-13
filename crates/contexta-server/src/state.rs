//! Shared Axum application state holding infrastructure dependencies behind trait boundaries.

use std::sync::Arc;

use sqlx::PgPool;
use tokio::sync::mpsc;

use crate::ai::worker::AiJob;
use crate::ai::AiServices;
use crate::config::{AiConfig, JwtConfig};
use crate::sms::SmsProvider;
use crate::storage::StorageProvider;
use crate::ws::WsHub;

/// Shared application state injected into Axum handlers and background workers.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub sms: Arc<dyn SmsProvider>,
    pub storage: Arc<dyn StorageProvider>,
    pub ws: WsHub,
    pub jwt: JwtConfig,
    pub ai: AiServices,
    pub ai_tx: Option<mpsc::Sender<AiJob>>,
}

impl AppState {
    /// Constructs a new [`AppState`] with default no-op AI services (use [`Self::with_ai`] and
    /// [`Self::with_ai_queue`] to attach live AI providers and the background worker channel).
    pub fn new(
        db: PgPool,
        sms: Arc<dyn SmsProvider>,
        storage: Arc<dyn StorageProvider>,
        ws: WsHub,
        jwt: JwtConfig,
    ) -> Self {
        Self {
            db,
            sms,
            storage,
            ws,
            jwt,
            ai: AiServices::noop(AiConfig::default()),
            ai_tx: None,
        }
    }

    /// Attaches [`AiServices`] to this [`AppState`].
    pub fn with_ai(mut self, ai: AiServices) -> Self {
        self.ai = ai;
        self
    }

    /// Attaches the bounded background worker [`mpsc::Sender`] to this [`AppState`].
    pub fn with_ai_queue(mut self, ai_tx: mpsc::Sender<AiJob>) -> Self {
        self.ai_tx = Some(ai_tx);
        self
    }

    /// Enqueues an [`AiJob`] without ever blocking the calling HTTP request handler.
    pub fn enqueue_ai_job(&self, job: AiJob) {
        if let Some(ref tx) = self.ai_tx {
            if let Err(err) = tx.try_send(job) {
                tracing::warn!(error = %err, "failed to enqueue AI job; dropping to keep REST non-blocking");
            }
        }
    }
}
