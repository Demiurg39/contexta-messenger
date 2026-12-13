//! Live PostgreSQL integration tests for Stage 1 endpoints.
//!
//! Marked `#[ignore = "requires live postgres"]` so `nix flake check` passes offline.
//! Execute locally with: `nix develop -c cargo nextest run --run-ignored all`

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use contexta_common::UserProfile;
use contexta_server::auth::VerifyOtpResponse;
use contexta_server::build_router;
use contexta_server::config::JwtConfig;
use contexta_server::sms::{SmsError, SmsProvider};
use contexta_server::state::AppState;
use contexta_server::storage::LocalDiskStorage;
use contexta_server::ws::WsHub;
use http_body_util::BodyExt;
use rand::Rng;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use tempfile::TempDir;
use tower::ServiceExt;

#[derive(Default)]
struct RecordingSmsProvider {
    sent: Mutex<HashMap<String, String>>,
}

impl RecordingSmsProvider {
    fn last_code(&self, phone: &str) -> String {
        self.sent
            .lock()
            .expect("lock sms map")
            .get(phone)
            .cloned()
            .expect("OTP code should have been recorded")
    }
}

#[async_trait]
impl SmsProvider for RecordingSmsProvider {
    async fn send_otp(&self, phone: &str, code: &str) -> Result<(), SmsError> {
        self.sent
            .lock()
            .expect("lock sms map")
            .insert(phone.to_owned(), code.to_owned());
        Ok(())
    }
}

struct TestHarness {
    app: Router,
    sms: Arc<RecordingSmsProvider>,
    _storage_dir: TempDir,
}

impl TestHarness {
    async fn new() -> Self {
        let _ = dotenvy::dotenv();
        let db_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://contexta:contexta@localhost:5432/contexta".to_owned());

        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&db_url)
            .await
            .expect("connect to local postgres");

        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("run migrations");

        let sms = Arc::new(RecordingSmsProvider::default());
        let storage_dir = TempDir::new().expect("temp storage dir");
        let state = AppState::new(
            pool,
            sms.clone(),
            Arc::new(LocalDiskStorage::new(storage_dir.path())),
            WsHub::new(),
            JwtConfig::new("integration-test-jwt-secret-0123456789", 3600).expect("jwt config"),
        );

        Self {
            app: build_router(state),
            sms,
            _storage_dir: storage_dir,
        }
    }

    async fn send_json(
        &self,
        method: Method,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(tok) = token {
            builder = builder.header(AUTHORIZATION, format!("Bearer {tok}"));
        }
        let req = match body {
            Some(v) => builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };

        let resp = self.app.clone().oneshot(req).await.expect("router oneshot");
        let status = resp.status();
        let bytes = resp
            .into_body()
            .collect()
            .await
            .expect("collect body")
            .to_bytes();
        let parsed = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
        };
        (status, parsed)
    }

    async fn register_user(&self, first_name: &str, username: &str) -> (String, UserProfile) {
        let phone = random_phone();
        let (status, _) = self
            .send_json(
                Method::POST,
                "/api/v1/auth/request-otp",
                None,
                Some(json!({ "phone": phone })),
            )
            .await;
        assert_eq!(status, StatusCode::OK);

        let code = self.sms.last_code(&phone);
        let (status, body) = self
            .send_json(
                Method::POST,
                "/api/v1/auth/verify-otp",
                None,
                Some(json!({ "phone": phone, "code": code })),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        let verify: VerifyOtpResponse = serde_json::from_value(body).expect("verify response");
        assert!(verify.is_new_user);

        let (status, body) = self
            .send_json(
                Method::POST,
                "/api/v1/auth/complete-profile",
                Some(&verify.token),
                Some(json!({
                    "first_name": first_name,
                    "username": username,
                })),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        let profile: UserProfile = serde_json::from_value(body).expect("profile");
        (verify.token, profile)
    }
}

fn random_phone() -> String {
    let mut rng = rand::rng();
    let suffix: u64 = rng.random_range(1_000_000_000..9_999_999_999);
    format!("+1{suffix}")
}

fn random_username(prefix: &str) -> String {
    let mut rng = rand::rng();
    let suffix: u32 = rng.random_range(100_000..999_999);
    format!("{prefix}_{suffix}")
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn auth_new_user_and_existing_user_profile_flow() {
    let h = TestHarness::new().await;
    let phone = random_phone();
    let uname = random_username("alice");

    // 1. Request OTP
    let (status, _) = h
        .send_json(
            Method::POST,
            "/api/v1/auth/request-otp",
            None,
            Some(json!({ "phone": phone })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let code = h.sms.last_code(&phone);

    // 2. Wrong OTP fails
    let (status, _) = h
        .send_json(
            Method::POST,
            "/api/v1/auth/verify-otp",
            None,
            Some(json!({ "phone": phone, "code": "000000" })),
        )
        .await;
    if code != "000000" {
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    // 3. Correct OTP succeeds with is_new_user = true
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/auth/verify-otp",
            None,
            Some(json!({ "phone": phone, "code": code })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let verified: VerifyOtpResponse = serde_json::from_value(body).expect("verify response");
    assert!(verified.is_new_user);
    assert!(!verified.profile.is_profile_complete);

    // 4. Replaying the same OTP fails
    let (status, _) = h
        .send_json(
            Method::POST,
            "/api/v1/auth/verify-otp",
            None,
            Some(json!({ "phone": phone, "code": code })),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 5. Complete profile
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/auth/complete-profile",
            Some(&verified.token),
            Some(json!({
                "first_name": "Alice",
                "last_name": "Mercer",
                "username": format!("@{uname}"),
                "bio": "Building Contexta",
                "birthday": "1996-05-14",
                "avatar_url": "https://cdn.contexta.app/avatars/alice.png"
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let completed: UserProfile = serde_json::from_value(body).expect("completed profile");
    assert!(completed.is_profile_complete);
    assert_eq!(completed.first_name.as_deref(), Some("Alice"));
    assert_eq!(completed.last_name.as_deref(), Some("Mercer"));
    assert_eq!(completed.display_name.as_deref(), Some("Alice Mercer"));
    assert_eq!(completed.username.as_deref(), Some(uname.as_str()));
    assert_eq!(completed.birthday.as_deref(), Some("1996-05-14"));

    // 6. GET /api/v1/users/me & PATCH /api/v1/users/me
    let (status, body) = h
        .send_json(Method::GET, "/api/v1/users/me", Some(&verified.token), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let me: UserProfile = serde_json::from_value(body).expect("me");
    assert_eq!(me.id, completed.id);

    let (status, body) = h
        .send_json(
            Method::PATCH,
            "/api/v1/users/me",
            Some(&verified.token),
            Some(json!({ "bio": "Updated bio" })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let patched: UserProfile = serde_json::from_value(body).expect("patched");
    assert_eq!(patched.bio.as_deref(), Some("Updated bio"));

    // 7. Lookup by @username and phone
    let (status, body) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/users/lookup?q=@{uname}"),
            Some(&verified.token),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let looked_up: UserProfile = serde_json::from_value(body).expect("lookup by username");
    assert_eq!(looked_up.id, completed.id);

    let encoded_phone = phone.replace('+', "%2B");
    let (status, body) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/users/lookup?q={encoded_phone}"),
            Some(&verified.token),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let looked_up_phone: UserProfile = serde_json::from_value(body).expect("lookup by phone");
    assert_eq!(looked_up_phone.id, completed.id);

    // 8. Duplicate username returns 409 Conflict
    let (other_token, _) = h.register_user("Bob", &random_username("bob")).await;
    let (status, _) = h
        .send_json(
            Method::PATCH,
            "/api/v1/users/me",
            Some(&other_token),
            Some(json!({ "username": uname })),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // 9. Existing user signs in again -> is_new_user = false
    let (status, _) = h
        .send_json(
            Method::POST,
            "/api/v1/auth/request-otp",
            None,
            Some(json!({ "phone": phone })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let code2 = h.sms.last_code(&phone);
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/auth/verify-otp",
            None,
            Some(json!({ "phone": phone, "code": code2 })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let relogin: VerifyOtpResponse = serde_json::from_value(body).expect("relogin");
    assert!(!relogin.is_new_user);
    assert_eq!(relogin.profile.id, completed.id);
}
