//! Non-blocking bounded background AI worker loop with graceful shutdown.

use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::state::AppState;

/// Default bounded capacity for the background AI job queue.
pub const AI_QUEUE_CAPACITY: usize = 1024;

/// Asynchronous AI job enqueued by REST handlers after persisting a message or attachment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiJob {
    /// Runs the full proactive AI pipeline (transcription, threading, memory, twin, anti-fraud)
    /// for a newly persisted message.
    ProcessMessage {
        message_id: Uuid,
        chat_id: Uuid,
        sender_id: Uuid,
    },
}

/// Creates a bounded [`mpsc`] channel pair for dispatching [`AiJob`]s.
pub fn create_job_channel() -> (mpsc::Sender<AiJob>, mpsc::Receiver<AiJob>) {
    mpsc::channel(AI_QUEUE_CAPACITY)
}

/// Spawns the background AI worker task listening for [`AiJob`]s until `shutdown` fires
/// or all senders are dropped.
pub fn spawn_ai_worker(
    state: AppState,
    mut rx: mpsc::Receiver<AiJob>,
    mut shutdown: watch::Receiver<bool>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        tracing::info!("AI background worker started");
        loop {
            tokio::select! {
                biased;
                _ = shutdown.changed() => {
                    if *shutdown.borrow() {
                        tracing::info!("AI background worker shutting down gracefully");
                        break;
                    }
                }
                maybe_job = rx.recv() => {
                    match maybe_job {
                        Some(job) => process_job(&state, job).await,
                        None => {
                            tracing::info!("AI job channel closed; worker exiting");
                            break;
                        }
                    }
                }
            }
        }
    })
}

/// Executes a single [`AiJob`] end-to-end without ever panicking or propagating transient AI errors.
pub async fn process_job(_state: &AppState, job: AiJob) {
    match job {
        AiJob::ProcessMessage {
            message_id,
            chat_id,
            sender_id,
        } => {
            tracing::debug!(
                %message_id,
                %chat_id,
                %sender_id,
                "AI worker dequeued ProcessMessage job"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use sqlx::postgres::PgPoolOptions;
    use tempfile::tempdir;

    use super::*;
    use crate::config::JwtConfig;
    use crate::sms::ConsoleSmsProvider;
    use crate::storage::LocalDiskStorage;
    use crate::ws::WsHub;

    #[tokio::test]
    async fn worker_processes_jobs_and_shuts_down_gracefully() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://contexta:contexta@localhost:5432/contexta")
            .expect("lazy pool");
        let dir = tempdir().expect("tempdir");
        let (tx, rx) = create_job_channel();
        let state = AppState::new(
            pool,
            Arc::new(ConsoleSmsProvider),
            Arc::new(LocalDiskStorage::new(dir.path())),
            WsHub::new(),
            JwtConfig::new("test-jwt-secret-0123456789", 3600).expect("jwt"),
        )
        .with_ai_queue(tx);

        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let handle = spawn_ai_worker(state.clone(), rx, shutdown_rx);

        state.enqueue_ai_job(AiJob::ProcessMessage {
            message_id: Uuid::new_v4(),
            chat_id: Uuid::new_v4(),
            sender_id: Uuid::new_v4(),
        });

        tokio::time::sleep(Duration::from_millis(20)).await;
        let _ = shutdown_tx.send(true);
        tokio::time::timeout(Duration::from_secs(2), handle)
            .await
            .expect("worker should exit promptly on shutdown")
            .expect("worker task should not panic");
    }
}
