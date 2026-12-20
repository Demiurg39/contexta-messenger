use contexta_common::{AuthResultDto, ContextaError, UserGender, UserProfile};

use crate::http::ApiClient;
use crate::runtime::ClientRuntime;

fn validate_phone(phone: &str) -> Result<String, ContextaError> {
    let trimmed = phone.trim();
    if !trimmed.starts_with('+')
        || trimmed.len() < 8
        || trimmed.len() > 16
        || !trimmed[1..].bytes().all(|b| b.is_ascii_digit())
    {
        return Err(ContextaError::Validation(
            "phone must be in E.164 format (e.g. +15550101234)".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

/// Requests an SMS OTP verification code for the given phone number.
pub async fn request_otp(phone: String) -> Result<(), ContextaError> {
    let normalized = validate_phone(&phone)?;
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).request_otp(&normalized).await
}

/// Verifies an SMS OTP code, persists the JWT token and profile locally, and returns `AuthResultDto`.
pub async fn verify_otp(phone: String, code: String) -> Result<AuthResultDto, ContextaError> {
    let normalized_phone = validate_phone(&phone)?;
    let trimmed_code = code.trim();
    if trimmed_code.len() != 6 || !trimmed_code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ContextaError::Validation(
            "OTP code must be 6 digits".to_owned(),
        ));
    }

    let ctx = ClientRuntime::global().context().await?;
    let result = ApiClient::new(ctx.clone())
        .verify_otp(&normalized_phone, trimmed_code)
        .await?;

    let prev_user_id = ctx.db.load_profile().await?.map(|p| p.id);
    if prev_user_id != Some(result.user.id) {
        ctx.cancel_ws().await;
        ctx.db.clear_all().await?;
    }

    ctx.set_auth_token(Some(result.access_token.clone())).await;
    ctx.db.save_profile(result.user.clone()).await?;
    Ok(result)
}

/// Completes onboarding profile fields for a newly registered user and updates the local profile cache.
pub async fn complete_profile(
    first_name: String,
    last_name: Option<String>,
    username: Option<String>,
    bio: Option<String>,
    birthday: Option<String>,
    avatar_url: Option<String>,
    gender: Option<UserGender>,
) -> Result<UserProfile, ContextaError> {
    let trimmed_first = first_name.trim().to_owned();
    if trimmed_first.is_empty() {
        return Err(ContextaError::Validation(
            "first_name cannot be empty".to_owned(),
        ));
    }

    let ctx = ClientRuntime::global().context().await?;
    let profile = ApiClient::new(ctx.clone())
        .complete_profile(
            trimmed_first,
            last_name,
            username,
            bio,
            birthday,
            avatar_url,
            gender,
        )
        .await?;
    ctx.db.save_profile(profile.clone()).await?;
    Ok(profile)
}

/// Updates editable profile fields for the authenticated user and updates the local profile cache.
pub async fn update_profile(
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
    bio: Option<String>,
    birthday: Option<String>,
    avatar_url: Option<String>,
    gender: Option<UserGender>,
) -> Result<UserProfile, ContextaError> {
    if let Some(ref name) = first_name {
        if name.trim().is_empty() {
            return Err(ContextaError::Validation(
                "first_name cannot be blank".to_owned(),
            ));
        }
    }

    let ctx = ClientRuntime::global().context().await?;
    let profile = ApiClient::new(ctx.clone())
        .update_profile(
            first_name, last_name, username, bio, birthday, avatar_url, gender,
        )
        .await?;
    ctx.db.save_profile(profile.clone()).await?;
    Ok(profile)
}

/// Fetches the authenticated user's profile (falling back to cached local profile on network error).
pub async fn get_my_profile() -> Result<UserProfile, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    match ApiClient::new(ctx.clone()).get_me().await {
        Ok(profile) => {
            let prev_user_id = ctx.db.load_profile().await?.map(|p| p.id);
            if prev_user_id.is_some() && prev_user_id != Some(profile.id) {
                ctx.db.clear_all().await?;
            }
            ctx.db.save_profile(profile.clone()).await?;
            Ok(profile)
        }
        Err(ContextaError::Network(err)) => ctx
            .db
            .load_profile()
            .await?
            .ok_or(ContextaError::Network(err)),
        Err(err) => Err(err),
    }
}

/// Looks up another user by E.164 phone number or `@username`.
pub async fn lookup_user(query: String) -> Result<UserProfile, ContextaError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(ContextaError::Validation(
            "lookup query cannot be empty".to_owned(),
        ));
    }
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).lookup_user(trimmed).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn auth_input_validation_rejects_bad_phone_code_and_name() {
        assert!(matches!(
            request_otp("invalid".to_owned()).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            verify_otp("+15550101234".to_owned(), "123".to_owned()).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            complete_profile("   ".to_owned(), None, None, None, None, None, None).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            update_profile(Some("  ".to_owned()), None, None, None, None, None, None).await,
            Err(ContextaError::Validation(_))
        ));
        assert!(matches!(
            lookup_user("   ".to_owned()).await,
            Err(ContextaError::Validation(_))
        ));
    }
}
