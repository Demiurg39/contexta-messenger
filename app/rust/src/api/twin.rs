use contexta_common::{
    ContextaError, FraudAlertDto, TwinFeedbackOutcome, TwinMode, TwinSettingsDto,
};
use uuid::Uuid;

use crate::http::ApiClient;
use crate::runtime::ClientRuntime;

fn parse_chat_id(raw: &str) -> Result<Uuid, ContextaError> {
    Uuid::parse_str(raw.trim())
        .map_err(|err| ContextaError::Validation(format!("invalid chat_id: {err}")))
}

/// Fetches the authenticated user's digital twin settings.
pub async fn get_twin_settings() -> Result<TwinSettingsDto, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).get_twin_settings().await
}

/// Updates the authenticated user's digital twin configuration (including simultaneous
/// online Ghost-Text and offline Auto-Reply toggles).
#[allow(clippy::too_many_arguments)]
pub async fn update_twin_settings(
    enabled: bool,
    mode: TwinMode,
    ghost_text_enabled: Option<bool>,
    auto_reply_when_offline: Option<bool>,
    persona_prompt: String,
    active_from: Option<String>,
    active_until: Option<String>,
    auto_reply_delay_secs: u32,
) -> Result<TwinSettingsDto, ContextaError> {
    if auto_reply_delay_secs > 3600 {
        return Err(ContextaError::Validation(
            "auto_reply_delay_secs must be 3600 or less".to_owned(),
        ));
    }

    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx)
        .update_twin_settings(
            enabled,
            mode,
            ghost_text_enabled,
            auto_reply_when_offline,
            persona_prompt.trim().to_owned(),
            active_from,
            active_until,
            auto_reply_delay_secs,
        )
        .await
}

/// Records implicit feedback (`accepted`, `edited`, or `dismissed`) on a server Ghost-Text draft.
pub async fn submit_twin_feedback(
    chat_id: String,
    suggested_text: String,
    actual_text: Option<String>,
    outcome: TwinFeedbackOutcome,
) -> Result<(), ContextaError> {
    let parsed_chat_id = parse_chat_id(&chat_id)?;
    let trimmed_suggested = suggested_text.trim().to_owned();
    if trimmed_suggested.is_empty() {
        return Err(ContextaError::Validation(
            "suggested_text cannot be empty".to_owned(),
        ));
    }

    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx)
        .submit_twin_feedback(parsed_chat_id, trimmed_suggested, actual_text, outcome)
        .await
}

/// Requests an on-demand Digital Twin Ghost-Text suggestion for `chat_id` (optionally completing
/// the user's partial `draft_prefix`).
pub async fn request_twin_suggestion(
    chat_id: String,
    draft_prefix: Option<String>,
) -> Result<Option<String>, ContextaError> {
    let parsed_chat_id = parse_chat_id(&chat_id)?;
    let cleaned_prefix = draft_prefix
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty());

    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx)
        .request_twin_suggestion(parsed_chat_id, cleaned_prefix)
        .await
}

/// Level 0 zero-latency local phrase completer querying the user's own human-sent messages in
/// SQLite (`sent_by_twin == false`) with current-chat priority and zero network calls.
pub async fn suggest_local_completion(
    chat_id: String,
    prefix: String,
) -> Result<Option<String>, ContextaError> {
    if prefix.trim().chars().count() < 3 {
        return Ok(None);
    }
    let parsed_chat_id = parse_chat_id(&chat_id)?;
    let ctx = ClientRuntime::global().context().await?;
    ctx.db
        .suggest_local_completion(parsed_chat_id, prefix)
        .await
}

/// Fetches active (non-dismissed) persisted fraud alerts for the authenticated user,
/// optionally scoped to a specific `chat_id`.
pub async fn get_fraud_alerts(chat_id: Option<Uuid>) -> Result<Vec<FraudAlertDto>, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).get_fraud_alerts(chat_id).await
}

/// Dismisses a fraud alert so it is no longer shown as active.
pub async fn dismiss_fraud_alert(alert_id: Uuid) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).dismiss_fraud_alert(alert_id).await
}

/// Blocks another user and prevents future direct communication.
pub async fn block_user(user_id: Uuid) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).block_user(user_id).await
}

/// Unblocks a previously blocked user.
pub async fn unblock_user(user_id: Uuid) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).unblock_user(user_id).await
}

/// Registers a push notification device token (FCM / APNs) with the backend.
pub async fn register_device(platform: String, token: String) -> Result<(), ContextaError> {
    let trimmed_platform = platform.trim().to_owned();
    let trimmed_token = token.trim().to_owned();
    if trimmed_platform.is_empty() || trimmed_token.is_empty() {
        return Err(ContextaError::Validation(
            "platform and token cannot be empty".to_owned(),
        ));
    }
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx)
        .register_device(trimmed_platform, trimmed_token)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn twin_and_device_validation_rejects_invalid_inputs() {
        assert!(matches!(
            update_twin_settings(
                true,
                TwinMode::AutoReply,
                Some(true),
                Some(true),
                String::new(),
                None,
                None,
                3601
            )
            .await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            register_device("".to_owned(), "tok".to_owned()).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            submit_twin_feedback(
                "not-a-uuid".to_owned(),
                "hi".to_owned(),
                None,
                TwinFeedbackOutcome::Dismissed
            )
            .await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            suggest_local_completion(Uuid::new_v4().to_string(), "ab".to_owned()).await,
            Ok(None)
        ));
    }
}
