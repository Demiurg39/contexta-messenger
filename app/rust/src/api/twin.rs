use contexta_common::{ContextaError, TwinMode, TwinSettingsDto};
use uuid::Uuid;

use crate::http::ApiClient;
use crate::runtime::ClientRuntime;

/// Fetches the authenticated user's digital twin settings.
pub async fn get_twin_settings() -> Result<TwinSettingsDto, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).get_twin_settings().await
}

/// Updates the authenticated user's digital twin configuration.
pub async fn update_twin_settings(
    enabled: bool,
    mode: TwinMode,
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
            persona_prompt.trim().to_owned(),
            active_from,
            active_until,
            auto_reply_delay_secs,
        )
        .await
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
            update_twin_settings(true, TwinMode::AutoReply, String::new(), None, None, 3601).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            register_device("".to_owned(), "tok".to_owned()).await,
            Err(ContextaError::Validation(_))
        ));
    }
}
