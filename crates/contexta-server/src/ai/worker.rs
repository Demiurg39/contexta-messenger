//! Non-blocking bounded background AI worker loop with an adaptive per-chat session state machine,
//! Unified Session Digest batching, and graceful shutdown.

use std::collections::HashMap;
use std::time::Duration;

use contexta_common::MessageKind;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::ai::session::{
    are_all_chat_members_offline, digest_chat_session, evaluate_all_participants_offline,
    evaluate_message_arrival, evaluate_typing_activity, SessionPolicy, SessionScheduleDecision,
    SessionTimerMode,
};
use crate::ai::{antifraud, memory, threading, transcription, twin};
use crate::chats;
use crate::messages;
use crate::state::AppState;

/// Default bounded capacity for the background AI job queue.
pub const AI_QUEUE_CAPACITY: usize = 1024;

/// Asynchronous AI job enqueued by REST/WebSocket handlers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiJob {
    /// Runs immediate per-message tasks (voice transcription, anti-fraud, digital twin) and
    /// buffers the message into the chat's adaptive session for Unified Session Digest.
    ProcessMessage {
        message_id: Uuid,
        chat_id: Uuid,
        sender_id: Uuid,
    },
    /// Legacy explicit clustering flush (delegates to `threading::cluster_chat_batch`).
    ClusterChatThreads { chat_id: Uuid },
    /// Flushes the chat's buffered messages into one Unified Session Digest LLM pass.
    FlushSession { chat_id: Uuid },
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
    /// Triggers background style reflection after new Digital Twin feedback accumulates.
    ReflectTwinStyle { user_id: Uuid },
}

/// Creates a bounded [`mpsc`] channel pair for dispatching [`AiJob`]s.
pub fn create_job_channel() -> (mpsc::Sender<AiJob>, mpsc::Receiver<AiJob>) {
    mpsc::channel(AI_QUEUE_CAPACITY)
}

struct ChatSessionBuffer {
    message_ids: Vec<Uuid>,
    timer: Option<JoinHandle<()>>,
    mode: Option<SessionTimerMode>,
}

impl ChatSessionBuffer {
    fn new() -> Self {
        Self {
            message_ids: Vec::new(),
            timer: None,
            mode: None,
        }
    }

    fn cancel_timer(&mut self) {
        if let Some(handle) = self.timer.take() {
            handle.abort();
        }
    }
}

fn session_policy(state: &AppState) -> SessionPolicy {
    SessionPolicy {
        idle_secs: state.ai.config.session_idle_secs,
        offline_secs: state.ai.config.session_offline_secs,
        max_messages: state.ai.config.session_max_messages,
    }
}

fn arm_session_timer(
    state: &AppState,
    chat_id: Uuid,
    buffer: &mut ChatSessionBuffer,
    delay_secs: u64,
    mode: SessionTimerMode,
) {
    buffer.cancel_timer();
    buffer.mode = Some(mode);
    let state_clone = state.clone();
    buffer.timer = Some(tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(delay_secs)).await;
        state_clone.enqueue_ai_job(AiJob::FlushSession { chat_id });
    }));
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
        let mut sessions: HashMap<Uuid, ChatSessionBuffer> = HashMap::new();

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
                                _ = handle_worker_job(&state, job, &mut sessions) => {}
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

        for (_, mut entry) in sessions {
            entry.cancel_timer();
        }
    })
}

fn buffer_message_for_session(
    state: &AppState,
    chat_id: Uuid,
    message_id: Uuid,
    sessions: &mut HashMap<Uuid, ChatSessionBuffer>,
    policy: SessionPolicy,
) {
    let entry = sessions
        .entry(chat_id)
        .or_insert_with(ChatSessionBuffer::new);
    if !entry.message_ids.contains(&message_id) {
        entry.message_ids.push(message_id);
    }

    match evaluate_message_arrival(entry.message_ids.len(), policy) {
        SessionScheduleDecision::FlushNow => {
            let message_ids = std::mem::take(&mut entry.message_ids);
            entry.cancel_timer();
            entry.mode = None;
            let state_clone = state.clone();
            tokio::spawn(async move {
                digest_chat_session(&state_clone, chat_id, message_ids).await;
            });
        }
        SessionScheduleDecision::ArmTimer { delay_secs, mode } => {
            arm_session_timer(state, chat_id, entry, delay_secs, mode);
        }
        SessionScheduleDecision::NoChange => {}
    }
}

async fn handle_worker_job(
    state: &AppState,
    job: AiJob,
    sessions: &mut HashMap<Uuid, ChatSessionBuffer>,
) {
    let policy = session_policy(state);

    match job {
        AiJob::ProcessMessage {
            message_id,
            chat_id,
            sender_id,
        } => {
            let has_text =
                run_immediate_message_stages(state, message_id, chat_id, sender_id).await;
            if !has_text {
                return;
            }

            buffer_message_for_session(state, chat_id, message_id, sessions, policy);
        }
        AiJob::TypingActivity { chat_id, .. } => {
            if let Some(entry) = sessions.get_mut(&chat_id) {
                let has_buffered = !entry.message_ids.is_empty();
                if let SessionScheduleDecision::ArmTimer { delay_secs, mode } =
                    evaluate_typing_activity(has_buffered, policy)
                {
                    arm_session_timer(state, chat_id, entry, delay_secs, mode);
                }
            }
        }
        AiJob::UserWentOffline { user_id } => {
            let candidate_chats: Vec<Uuid> = sessions
                .iter()
                .filter_map(|(&cid, buf)| (!buf.message_ids.is_empty()).then_some(cid))
                .collect();

            for chat_id in candidate_chats {
                let members = chats::chat_member_ids(&state.db, chat_id)
                    .await
                    .unwrap_or_default();
                if !members.contains(&user_id) {
                    continue;
                }
                if !are_all_chat_members_offline(state, chat_id).await {
                    continue;
                }
                if let Some(entry) = sessions.get_mut(&chat_id) {
                    if let SessionScheduleDecision::ArmTimer { delay_secs, mode } =
                        evaluate_all_participants_offline(
                            !entry.message_ids.is_empty(),
                            entry.mode,
                            policy,
                        )
                    {
                        arm_session_timer(state, chat_id, entry, delay_secs, mode);
                    }
                }
            }
        }
        AiJob::FlushSession { chat_id } => {
            if let Some(mut entry) = sessions.remove(&chat_id) {
                entry.cancel_timer();
                let message_ids = entry.message_ids;
                if !message_ids.is_empty() {
                    let state_clone = state.clone();
                    tokio::spawn(async move {
                        digest_chat_session(&state_clone, chat_id, message_ids).await;
                    });
                }
            }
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
                if let Ok(Some(updated_msg)) =
                    messages::fetch_message_dto(&state.db, message_id).await
                {
                    let antifraud_fut =
                        antifraud::evaluate_antifraud(state, &updated_msg, Some(&transcript));
                    let state_clone = state.clone();
                    let msg_clone = updated_msg.clone();
                    let content_clone = transcript.clone();
                    let twin_fut = async move {
                        tokio::spawn(async move {
                            twin::process_digital_twin(&state_clone, &msg_clone, &content_clone)
                                .await;
                        });
                    };
                    tokio::join!(antifraud_fut, twin_fut);
                }
                buffer_message_for_session(state, chat_id, message_id, sessions, policy);
            }
        }
        AiJob::ReflectTwinStyle { user_id } => {
            let state_clone = state.clone();
            tokio::spawn(async move {
                twin::run_style_reflection(&state_clone, user_id).await;
            });
        }
    }
}

/// Runs the immediate per-message stages in the live background worker:
/// 1. Voice transcription (if `Voice` without transcript)
/// 2. Two-Tier Anti-Fraud (Tier 1 instant Rust heuristics + Tier 2 LLM if active)
/// 3. Presence-driven Digital Twin (debounced per `(chat_id, target_user_id)`)
///
/// Returns `true` if the message has non-empty text/transcript eligible for Unified Session Digest.
async fn run_immediate_message_stages(
    state: &AppState,
    message_id: Uuid,
    chat_id: Uuid,
    _sender_id: Uuid,
) -> bool {
    let msg = match messages::fetch_message_dto(&state.db, message_id).await {
        Ok(Some(m)) => m,
        Ok(None) => return false,
        Err(err) => {
            tracing::warn!(%message_id, error = %err, "AI worker failed loading message");
            return false;
        }
    };

    // 1. Immediate Voice Transcription
    let transcript = if msg.kind == MessageKind::Voice && msg.transcript.is_none() {
        transcription::transcribe_voice_message(state, message_id, chat_id).await
    } else {
        msg.transcript.clone()
    };

    let effective_text = combine_message_text(msg.text.as_deref(), transcript.as_deref());

    let latest_msg = messages::fetch_message_dto(&state.db, message_id)
        .await
        .ok()
        .flatten()
        .unwrap_or(msg);

    // 2. Immediate Anti-Fraud (Tier 1 heuristics always run) + Presence-Driven Digital Twin
    let antifraud_fut =
        antifraud::evaluate_antifraud(state, &latest_msg, effective_text.as_deref());
    let twin_fut = async {
        if let Some(ref content) = effective_text {
            let state_clone = state.clone();
            let msg_clone = latest_msg.clone();
            let content_clone = content.clone();
            tokio::spawn(async move {
                twin::process_digital_twin(&state_clone, &msg_clone, &content_clone).await;
            });
        }
    };

    tokio::join!(antifraud_fut, twin_fut);
    effective_text.is_some()
}

fn combine_message_text(text: Option<&str>, transcript: Option<&str>) -> Option<String> {
    match (text, transcript) {
        (Some(t), Some(tr)) if !t.trim().is_empty() && !tr.trim().is_empty() => {
            Some(format!("{}\n{}", t.trim(), tr.trim()))
        }
        (Some(t), _) if !t.trim().is_empty() => Some(t.trim().to_owned()),
        (_, Some(tr)) if !tr.trim().is_empty() => Some(tr.trim().to_owned()),
        _ => None,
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
            let _ = process_message_pipeline_sync(state, message_id, chat_id, sender_id).await;
        }
        AiJob::ClusterChatThreads { chat_id } => {
            let _ = threading::cluster_chat_batch(state, chat_id).await;
        }
        AiJob::FlushSession { chat_id } => {
            let recent_ids: Vec<Uuid> = sqlx::query!(
                r#"
                SELECT id
                FROM messages
                WHERE chat_id = $1
                  AND deleted_at IS NULL
                ORDER BY created_at DESC
                LIMIT 20
                "#,
                chat_id
            )
            .fetch_all(&state.db)
            .await
            .map(|rows| rows.into_iter().map(|r| r.id).collect())
            .unwrap_or_default();
            digest_chat_session(state, chat_id, recent_ids).await;
        }
        AiJob::TranscribeVoice {
            message_id,
            chat_id,
        } => {
            if let Some(transcript) =
                transcription::transcribe_voice_message(state, message_id, chat_id).await
            {
                let _ = threading::persist_message_embedding(state, message_id, &transcript).await;
                if let Ok(Some(updated_msg)) =
                    messages::fetch_message_dto(&state.db, message_id).await
                {
                    antifraud::evaluate_antifraud(state, &updated_msg, Some(&transcript)).await;
                    twin::process_digital_twin(state, &updated_msg, &transcript).await;
                }
                digest_chat_session(state, chat_id, vec![message_id]).await;
            }
        }
        AiJob::ReflectTwinStyle { user_id } => {
            twin::run_style_reflection(state, user_id).await;
        }
        AiJob::UserWentOffline { .. } | AiJob::TypingActivity { .. } => {}
    }
}

/// Runs the synchronous per-message pipeline (retained for direct Stage 3 unit/integration tests).
async fn process_message_pipeline_sync(
    state: &AppState,
    message_id: Uuid,
    chat_id: Uuid,
    sender_id: Uuid,
) -> bool {
    let msg = match messages::fetch_message_dto(&state.db, message_id).await {
        Ok(Some(m)) => m,
        Ok(None) => return false,
        Err(err) => {
            tracing::warn!(%message_id, error = %err, "AI worker failed loading message");
            return false;
        }
    };

    let transcript = if msg.kind == MessageKind::Voice && msg.transcript.is_none() {
        transcription::transcribe_voice_message(state, message_id, chat_id).await
    } else {
        msg.transcript.clone()
    };

    let effective_text = combine_message_text(msg.text.as_deref(), transcript.as_deref());

    if let Some(ref content) = effective_text {
        let _ = threading::embed_and_assign_thread(state, message_id, chat_id, content).await;
    }

    let latest_msg = messages::fetch_message_dto(&state.db, message_id)
        .await
        .ok()
        .flatten()
        .unwrap_or(msg);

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
    effective_text.is_some()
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
