//! Digital Twin engine supporting Ghost-Text (`Suggest`) drafts and `AutoReply` responses
//! with strict recursion protection against twin-to-twin reply loops.

use contexta_common::{MessageDto, ServerEvent, TwinMode};
use serde_json::Value;
use uuid::Uuid;

use crate::ai::traits::AiError;
use crate::chats;
use crate::messages;
use crate::state::AppState;
use crate::twin::parse_twin_mode;

const TWIN_SYSTEM_PROMPT: &str = r#"You are a user's Digital Twin in a private messenger.
Reply ONLY if you have sufficient facts from the provided conversation history, memories, and persona instructions.
If required personal facts are missing or the message needs the human's direct decision, abstain by returning {"should_reply": false, "reply": null}.
Otherwise match the user's tone from their style examples and return strict JSON: {"should_reply": true, "reply": "..."}."#;

/// Parsed structured decision returned by the Digital Twin LLM prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwinDecision {
    pub should_reply: bool,
    pub reply: Option<String>,
}

/// Recursion guard: always skips Digital Twin processing for messages already sent by a twin.
pub fn should_skip_twin_for_message(sent_by_twin: bool) -> bool {
    sent_by_twin
}

/// Parses a Digital Twin LLM JSON response `{ should_reply, reply }`.
pub fn parse_twin_decision(raw: &Value) -> TwinDecision {
    let should_reply = raw
        .get("should_reply")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let reply = raw
        .get("reply")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    if should_reply && reply.is_some() {
        TwinDecision {
            should_reply: true,
            reply,
        }
    } else {
        TwinDecision {
            should_reply: false,
            reply: None,
        }
    }
}

/// Evaluates Digital Twin suggestions/auto-replies for all opted-in recipients of `msg`.
pub async fn process_digital_twin(state: &AppState, msg: &MessageDto, content: &str) {
    if should_skip_twin_for_message(msg.sent_by_twin) {
        tracing::debug!(message_id = %msg.id, "skipping digital twin for sent_by_twin message");
        return;
    }

    let trimmed = content.trim();
    if trimmed.is_empty() {
        return;
    }

    let candidates = match sqlx::query!(
        r#"
        SELECT
            cm.user_id,
            ts.mode,
            ts.persona_prompt
        FROM chat_members cm
        INNER JOIN twin_settings ts ON ts.user_id = cm.user_id
        WHERE cm.chat_id = $1
          AND cm.user_id <> $2
          AND cm.twin_enabled = TRUE
          AND ts.enabled = TRUE
          AND ts.mode IN ('suggest', 'auto_reply')
        "#,
        msg.chat_id,
        msg.sender_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            tracing::warn!(chat_id = %msg.chat_id, error = %err, "failed querying digital twin recipients");
            return;
        }
    };

    if candidates.is_empty() {
        return;
    }

    let recent_chat_rows = sqlx::query!(
        r#"
        SELECT sender_id, text, transcript
        FROM messages
        WHERE chat_id = $1
          AND deleted_at IS NULL
          AND (text IS NOT NULL OR transcript IS NOT NULL)
        ORDER BY created_at DESC
        LIMIT 10
        "#,
        msg.chat_id
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let chat_context: Vec<String> = recent_chat_rows
        .into_iter()
        .rev()
        .filter_map(|r| {
            let body = r.text.or(r.transcript)?;
            let t = body.trim();
            if t.is_empty() {
                None
            } else {
                Some(format!("[sender:{}] {}", r.sender_id, t))
            }
        })
        .collect();

    let memory_rows = sqlx::query!(
        r#"
        SELECT kind, content
        FROM chat_memories
        WHERE chat_id = $1
        ORDER BY created_at DESC
        LIMIT 8
        "#,
        msg.chat_id
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let memory_lines: Vec<String> = memory_rows
        .into_iter()
        .map(|m| format!("- [{}] {}", m.kind, m.content))
        .collect();

    let all_members = chats::chat_member_ids(&state.db, msg.chat_id)
        .await
        .unwrap_or_default();

    for candidate in candidates {
        let Ok(mode) = parse_twin_mode(&candidate.mode) else {
            continue;
        };
        if mode == TwinMode::Off {
            continue;
        }

        let style_rows = sqlx::query!(
            r#"
            SELECT text
            FROM messages
            WHERE sender_id = $1
              AND deleted_at IS NULL
              AND sent_by_twin = FALSE
              AND text IS NOT NULL
            ORDER BY created_at DESC
            LIMIT 8
            "#,
            candidate.user_id
        )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

        let style_examples: Vec<String> = style_rows
            .into_iter()
            .filter_map(|r| r.text)
            .filter(|s| !s.trim().is_empty())
            .collect();

        let prompt = format!(
            "Persona instructions: {}\n\nUser style examples:\n{}\n\nChat memories:\n{}\n\nRecent chat messages:\n{}\n\nLatest incoming message:\n{}",
            if candidate.persona_prompt.trim().is_empty() {
                "Be helpful, concise, and natural."
            } else {
                candidate.persona_prompt.as_str()
            },
            if style_examples.is_empty() {
                "(none)".to_owned()
            } else {
                style_examples.join("\n")
            },
            if memory_lines.is_empty() {
                "(none)".to_owned()
            } else {
                memory_lines.join("\n")
            },
            chat_context.join("\n"),
            trimmed
        );

        let raw_json = match state
            .ai
            .llm
            .complete_json(TWIN_SYSTEM_PROMPT, &prompt)
            .await
        {
            Ok(val) => val,
            Err(AiError::Disabled) => return,
            Err(err) => {
                tracing::warn!(user_id = %candidate.user_id, error = %err, "digital twin LLM call failed");
                continue;
            }
        };

        let decision = parse_twin_decision(&raw_json);
        let Some(reply_text) = decision.reply.filter(|_| decision.should_reply) else {
            continue;
        };

        match mode {
            TwinMode::Suggest => {
                state
                    .ws
                    .send_to_user(
                        candidate.user_id,
                        ServerEvent::TwinDraftSuggested {
                            chat_id: msg.chat_id,
                            suggested_text: reply_text,
                        },
                    )
                    .await;
            }
            TwinMode::AutoReply => {
                if let Some(sent) = persist_twin_reply(
                    state,
                    msg.chat_id,
                    candidate.user_id,
                    msg.thread_id,
                    &reply_text,
                )
                .await
                {
                    state
                        .ws
                        .broadcast_to_users(
                            &all_members,
                            ServerEvent::MessageReceived { message: sent },
                        )
                        .await;
                }
            }
            TwinMode::Off => {}
        }
    }
}

async fn persist_twin_reply(
    state: &AppState,
    chat_id: Uuid,
    twin_owner_id: Uuid,
    thread_id: Option<Uuid>,
    text: &str,
) -> Option<MessageDto> {
    let inserted = match sqlx::query!(
        r#"
        INSERT INTO messages (
            chat_id,
            sender_id,
            thread_id,
            kind,
            text,
            sent_by_twin,
            delivery_status
        )
        VALUES ($1, $2, $3, 'text', $4, TRUE, 'sent')
        RETURNING id
        "#,
        chat_id,
        twin_owner_id,
        thread_id,
        text
    )
    .fetch_one(&state.db)
    .await
    {
        Ok(row) => row,
        Err(err) => {
            tracing::warn!(%chat_id, %twin_owner_id, error = %err, "failed inserting twin auto-reply message");
            return None;
        }
    };

    let _ = sqlx::query!(
        r#"
        UPDATE chats
        SET updated_at = NOW()
        WHERE id = $1
        "#,
        chat_id
    )
    .execute(&state.db)
    .await;

    messages::fetch_message_dto(&state.db, inserted.id)
        .await
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn recursion_guard_skips_twin_originated_messages() {
        assert!(should_skip_twin_for_message(true));
        assert!(!should_skip_twin_for_message(false));
    }

    #[test]
    fn parse_twin_decision_handles_reply_and_abstention() {
        let yes = parse_twin_decision(&json!({
            "should_reply": true,
            "reply": "  I'll be there at 3pm!  "
        }));
        assert!(yes.should_reply);
        assert_eq!(yes.reply.as_deref(), Some("I'll be there at 3pm!"));

        let abstain = parse_twin_decision(&json!({
            "should_reply": false,
            "reply": "ignored"
        }));
        assert!(!abstain.should_reply);
        assert!(abstain.reply.is_none());

        let blank = parse_twin_decision(&json!({
            "should_reply": true,
            "reply": "   "
        }));
        assert!(!blank.should_reply);
        assert!(blank.reply.is_none());
    }
}
