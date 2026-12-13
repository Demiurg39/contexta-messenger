use chrono::Utc;
use contexta_common::{AuthResultDto, ContextaError, UserProfile};
use uuid::Uuid;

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
    let _ = validate_phone(&phone)?;
    Ok(())
}

/// Verifies an SMS OTP code and returns the authentication result including `is_new_user`.
pub async fn verify_otp(phone: String, code: String) -> Result<AuthResultDto, ContextaError> {
    let normalized_phone = validate_phone(&phone)?;
    let trimmed_code = code.trim();
    if trimmed_code.len() != 6 || !trimmed_code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ContextaError::Validation(
            "OTP code must be 6 digits".to_owned(),
        ));
    }

    // Stub behavior: treat codes ending in "0" as returning users to help UI flows test both states.
    let is_new_user = !trimmed_code.ends_with('0');

    Ok(AuthResultDto {
        access_token: format!("stub-jwt-{}", Uuid::new_v4()),
        is_new_user,
        user: UserProfile {
            id: Uuid::new_v4(),
            phone: normalized_phone,
            first_name: if is_new_user {
                None
            } else {
                Some("Contexta".to_owned())
            },
            last_name: if is_new_user {
                None
            } else {
                Some("User".to_owned())
            },
            display_name: if is_new_user {
                None
            } else {
                Some("Contexta User".to_owned())
            },
            username: if is_new_user {
                None
            } else {
                Some("contexta_user".to_owned())
            },
            bio: None,
            birthday: None,
            avatar_url: None,
            is_profile_complete: !is_new_user,
            is_online: true,
            last_seen_at: Some(Utc::now()),
        },
    })
}

/// Completes onboarding profile fields for a newly registered user.
pub async fn complete_profile(
    display_name: String,
    username: Option<String>,
    bio: Option<String>,
    avatar_url: Option<String>,
) -> Result<UserProfile, ContextaError> {
    let trimmed_name = display_name.trim();
    if trimmed_name.is_empty() {
        return Err(ContextaError::Validation(
            "display_name cannot be empty".to_owned(),
        ));
    }

    Ok(UserProfile {
        id: Uuid::new_v4(),
        phone: "+15550101234".to_owned(),
        first_name: Some(trimmed_name.to_owned()),
        last_name: None,
        display_name: Some(trimmed_name.to_owned()),
        username: username
            .map(|u| u.trim().to_owned())
            .filter(|u| !u.is_empty()),
        bio: bio.map(|b| b.trim().to_owned()).filter(|b| !b.is_empty()),
        birthday: None,
        avatar_url,
        is_profile_complete: true,
        is_online: true,
        last_seen_at: Some(Utc::now()),
    })
}

/// Updates editable profile fields for the authenticated user.
pub async fn update_profile(
    display_name: Option<String>,
    username: Option<String>,
    bio: Option<String>,
    avatar_url: Option<String>,
) -> Result<UserProfile, ContextaError> {
    if let Some(ref name) = display_name {
        if name.trim().is_empty() {
            return Err(ContextaError::Validation(
                "display_name cannot be blank".to_owned(),
            ));
        }
    }

    Ok(UserProfile {
        id: Uuid::new_v4(),
        phone: "+15550101234".to_owned(),
        first_name: display_name.as_ref().map(|n| n.trim().to_owned()),
        last_name: None,
        display_name: display_name.map(|n| n.trim().to_owned()),
        username: username
            .map(|u| u.trim().to_owned())
            .filter(|u| !u.is_empty()),
        bio: bio.map(|b| b.trim().to_owned()).filter(|b| !b.is_empty()),
        birthday: None,
        avatar_url,
        is_profile_complete: true,
        is_online: true,
        last_seen_at: Some(Utc::now()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn request_otp_validates_phone() {
        assert!(request_otp("+15550101234".to_owned()).await.is_ok());
        assert!(matches!(
            request_otp("invalid".to_owned()).await,
            Err(ContextaError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn verify_otp_returns_auth_result_with_is_new_user_flag() {
        let new_user = verify_otp("+15550101234".to_owned(), "123456".to_owned())
            .await
            .expect("new user verify");
        assert!(new_user.is_new_user);
        assert!(!new_user.user.is_profile_complete);
        assert!(!new_user.access_token.is_empty());

        let existing = verify_otp("+15550101234".to_owned(), "123450".to_owned())
            .await
            .expect("existing user verify");
        assert!(!existing.is_new_user);
        assert!(existing.user.is_profile_complete);

        assert!(matches!(
            verify_otp("+15550101234".to_owned(), "123".to_owned()).await,
            Err(ContextaError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn complete_and_update_profile_validate_display_name() {
        let completed = complete_profile(
            "  Alice  ".to_owned(),
            Some("alice".to_owned()),
            Some("Rust dev".to_owned()),
            None,
        )
        .await
        .expect("complete profile");
        assert_eq!(completed.display_name.as_deref(), Some("Alice"));
        assert!(completed.is_profile_complete);

        assert!(matches!(
            complete_profile("   ".to_owned(), None, None, None).await,
            Err(ContextaError::Validation(_))
        ));

        let updated = update_profile(Some("Alice B.".to_owned()), None, None, None)
            .await
            .expect("update profile");
        assert_eq!(updated.display_name.as_deref(), Some("Alice B."));

        assert!(matches!(
            update_profile(Some("  ".to_owned()), None, None, None).await,
            Err(ContextaError::Validation(_))
        ));
    }
}
