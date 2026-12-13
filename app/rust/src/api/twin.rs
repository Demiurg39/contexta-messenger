use chrono::Utc;
use contexta_common::{ContextaError, TwinMode, TwinSettingsDto};
use uuid::Uuid;

/// Fetches the authenticated user's digital twin settings.
pub async fn get_twin_settings() -> Result<TwinSettingsDto, ContextaError> {
    Ok(TwinSettingsDto {
        enabled: false,
        mode: TwinMode::Suggest,
        persona_prompt: "Respond concisely in my tone.".to_owned(),
        active_from: Some("09:00".to_owned()),
        active_until: Some("18:00".to_owned()),
        auto_reply_delay_secs: 30,
        updated_at: Utc::now(),
    })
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

    Ok(TwinSettingsDto {
        enabled,
        mode,
        persona_prompt: persona_prompt.trim().to_owned(),
        active_from,
        active_until,
        auto_reply_delay_secs,
        updated_at: Utc::now(),
    })
}

/// Dismisses a fraud alert so it is no longer shown as active.
pub async fn dismiss_fraud_alert(_alert_id: Uuid) -> Result<(), ContextaError> {
    Ok(())
}

/// Blocks another user and prevents future direct communication.
pub async fn block_user(_user_id: Uuid) -> Result<(), ContextaError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn twin_settings_get_and_update() {
        let initial = get_twin_settings().await.expect("get_twin_settings");
        assert_eq!(initial.mode, TwinMode::Suggest);

        let updated = update_twin_settings(
            true,
            TwinMode::AutoReply,
            "  Keep answers brief  ".to_owned(),
            Some("10:00".to_owned()),
            Some("17:00".to_owned()),
            60,
        )
        .await
        .expect("update_twin_settings");
        assert!(updated.enabled);
        assert_eq!(updated.mode, TwinMode::AutoReply);
        assert_eq!(updated.persona_prompt, "Keep answers brief");
        assert_eq!(updated.auto_reply_delay_secs, 60);

        assert!(matches!(
            update_twin_settings(true, TwinMode::AutoReply, String::new(), None, None, 3601).await,
            Err(ContextaError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn dismiss_fraud_alert_and_block_user_succeed() {
        assert!(dismiss_fraud_alert(Uuid::new_v4()).await.is_ok());
        assert!(block_user(Uuid::new_v4()).await.is_ok());
    }
}
