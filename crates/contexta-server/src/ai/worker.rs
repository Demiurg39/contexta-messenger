//! Non-blocking bounded background AI worker loop with graceful shutdown.

use contexta_common::MessageKind;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::ai::{antifraud, memory, threading, transcription, twin};
use crate::messages;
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
                        Some(job) => {
                            tokio::select! {
                                biased;
                                _ = shutdown.changed() => {
                                    if *shutdown.borrow() {
                                        tracing::info!("AI background worker interrupted during shutdown");
                                        break;
                                    }
                                }
                                _ = process_job(&state, job) => {}
                            }
                        }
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
pub async fn process_job(state: &AppState, job: AiJob) {
    match job {
        AiJob::ProcessMessage {
            message_id,
            chat_id,
            sender_id,
        } => {
            let msg = match messages::fetch_message_dto(&state.db, message_id).await {
                Ok(Some(m)) => m,
                Ok(None) => return,
                Err(err) => {
                    tracing::warn!(%message_id, error = %err, "AI worker failed loading message");
                    return;
                }
            };

            // 1. Voice transcription
            let transcript = if msg.kind == MessageKind::Voice && msg.transcript.is_none() {
                transcription::transcribe_voice_message(state, message_id, chat_id).await
            } else {
                msg.transcript.clone()
            };

            let effective_text = match (&msg.text, &transcript) {
                (Some(t), Some(tr)) if !t.trim().is_empty() && !tr.trim().is_empty() => {
                    Some(format!("{t}\n{tr}"))
                }
                (Some(t), _) if !t.trim().is_empty() => Some(t.clone()),
                (_, Some(tr)) if !tr.trim().is_empty() => Some(tr.clone()),
                _ => None,
            };

            // 2. Embeddings & Auto-Threading (must run before downstream reload so thread_id is set)
            if let Some(ref content) = effective_text {
                let _ =
                    threading::embed_and_assign_thread(state, message_id, chat_id, content).await;
            }

            // Reload message to capture updated transcript / thread_id before downstream checks.
            let latest_msg = messages::fetch_message_dto(&state.db, message_id)
                .await
                .ok()
                .flatten()
                .unwrap_or(msg);

            // 3. Run independent downstream stages (Live Chat Memory, Two-Tier Anti-Fraud, Digital Twin) concurrently.
            let memory_fut = async {
                if let Some(ref content) = effective_text {
                    memory::maybe_extract_memories(state, message_id, chat_id, sender_id, content)
                        .await;
                }
            };
            let antifraud_fut =
                antifraud::evaluate_antifraud(state, &latest_msg, effective_text.as_deref());
            let twin_fut = async {
                if let Some(ref content) = effective_text {
                    twin::process_digital_twin(state, &latest_msg, content).await;
                }
            };

            tokio::join!(memory_fut, antifraud_fut, twin_fut);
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
            .acquire_timeout(Duration::from_millis(100))
            .connect_lazy("postgres://contexta:contexta@127.0.0.1:1/contexta")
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
