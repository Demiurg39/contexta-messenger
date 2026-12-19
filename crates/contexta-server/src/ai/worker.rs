//! Non-blocking bounded background AI worker loop with debounced batched auto-threading
//! and graceful shutdown.

use std::collections::HashMap;
use std::time::Duration;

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
    /// Runs the full proactive AI pipeline (transcription, embeddings, memory, twin, anti-fraud)
    /// for a newly persisted message and schedules debounced batched auto-threading.
    ProcessMessage {
        message_id: Uuid,
        chat_id: Uuid,
        sender_id: Uuid,
    },
    /// Flushes debounced auto-threading for accumulated unclustered topical messages in a chat.
    ClusterChatThreads { chat_id: Uuid },
    /// Re-runs voice transcription on demand for an existing voice message.
    TranscribeVoice { message_id: Uuid, chat_id: Uuid },
    /// Signals that a user's last WebSocket connection closed (used to accelerate offline session flush).
    UserWentOffline { user_id: Uuid },
    /// Signals typing activity in a chat (resets the chat's session inactivity timer).
    TypingActivity {
        chat_id: Uuid,
        user_id: Uuid,
        is_typing: bool,
    },
}

/// Creates a bounded [`mpsc`] channel pair for dispatching [`AiJob`]s.
pub fn create_job_channel() -> (mpsc::Sender<AiJob>, mpsc::Receiver<AiJob>) {
    mpsc::channel(AI_QUEUE_CAPACITY)
}

struct PendingThreadBatch {
    count: usize,
    timer: Option<JoinHandle<()>>,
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
        let mut pending_batches: HashMap<Uuid, PendingThreadBatch> = HashMap::new();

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
                                _ = handle_worker_job(&state, job, &mut pending_batches) => {}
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

        for (_, mut entry) in pending_batches {
            if let Some(handle) = entry.timer.take() {
                handle.abort();
            }
        }
    })
}

async fn handle_worker_job(
    state: &AppState,
    job: AiJob,
    pending_batches: &mut HashMap<Uuid, PendingThreadBatch>,
) {
    match job {
        AiJob::ProcessMessage {
            message_id,
            chat_id,
            sender_id,
        } => {
            let should_schedule_threading =
                process_message_pipeline(state, message_id, chat_id, sender_id, false).await;

            if should_schedule_threading {
                let entry = pending_batches
                    .entry(chat_id)
                    .or_insert(PendingThreadBatch {
                        count: 0,
                        timer: None,
                    });
                entry.count += 1;

                if let Some(prev) = entry.timer.take() {
                    prev.abort();
                }

                if entry.count >= threading::THREAD_BATCH_IMMEDIATE_THRESHOLD {
                    entry.count = 0;
                    let _ = threading::cluster_chat_batch(state, chat_id).await;
                } else {
                    let state_clone = state.clone();
                    entry.timer = Some(tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(
                            threading::THREAD_BATCH_DEBOUNCE_SECS,
                        ))
                        .await;
                        state_clone.enqueue_ai_job(AiJob::ClusterChatThreads { chat_id });
                    }));
                }
            }
        }
        AiJob::ClusterChatThreads { chat_id } => {
            if let Some(entry) = pending_batches.get_mut(&chat_id) {
                entry.count = 0;
                if let Some(prev) = entry.timer.take() {
                    prev.abort();
                }
            }
            let _ = threading::cluster_chat_batch(state, chat_id).await;
        }
        AiJob::TranscribeVoice {
            message_id,
            chat_id,
        } => {
            if let Some(transcript) =
                transcription::transcribe_voice_message(state, message_id, chat_id).await
            {
                let _ = threading::persist_message_embedding(state, message_id, &transcript).await;
            }
        }
        AiJob::UserWentOffline { .. } | AiJob::TypingActivity { .. } => {}
    }
}

/// Executes a single [`AiJob`] end-to-end immediately (used by direct tests and synchronous paths)
/// without ever panicking or propagating transient AI errors.
pub async fn process_job(state: &AppState, job: AiJob) {
    match job {
        AiJob::ProcessMessage {
            message_id,
            chat_id,
            sender_id,
        } => {
            let _ = process_message_pipeline(state, message_id, chat_id, sender_id, true).await;
        }
        AiJob::ClusterChatThreads { chat_id } => {
            let _ = threading::cluster_chat_batch(state, chat_id).await;
        }
        AiJob::TranscribeVoice {
            message_id,
            chat_id,
        } => {
            if let Some(transcript) =
                transcription::transcribe_voice_message(state, message_id, chat_id).await
            {
                let _ = threading::persist_message_embedding(state, message_id, &transcript).await;
            }
        }
        AiJob::UserWentOffline { .. } | AiJob::TypingActivity { .. } => {}
    }
}

/// Runs transcription, embedding persistence, optional immediate threading, and concurrent downstream
/// stages (memory, anti-fraud, digital twin). Returns `true` if the message has topical content
/// eligible for debounced batch auto-threading.
async fn process_message_pipeline(
    state: &AppState,
    message_id: Uuid,
    chat_id: Uuid,
    sender_id: Uuid,
    run_threading_immediately: bool,
) -> bool {
    let msg = match messages::fetch_message_dto(&state.db, message_id).await {
        Ok(Some(m)) => m,
        Ok(None) => return false,
        Err(err) => {
            tracing::warn!(%message_id, error = %err, "AI worker failed loading message");
            return false;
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

    // 2. Embeddings (always immediate for RAG search) & optional immediate threading.
    let mut eligible_for_batch = false;
    if let Some(ref content) = effective_text {
        if run_threading_immediately {
            let _ = threading::embed_and_assign_thread(state, message_id, chat_id, content).await;
        } else if threading::persist_message_embedding(state, message_id, content)
            .await
            .is_some()
            && !threading::is_casual_small_talk(content)
        {
            eligible_for_batch = true;
        }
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
            memory::maybe_extract_memories(state, message_id, chat_id, sender_id, content).await;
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
    eligible_for_batch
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
