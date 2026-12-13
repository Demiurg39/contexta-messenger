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
use contexta_common::{
    ChatInfoDto, ChatKind, ChatSummary, MemoryItemDto, MessageDto, MessageKind, SearchQueryMode,
    SearchResponseDto, TwinMode, TwinSettingsDto, UserProfile,
};
use contexta_server::auth::VerifyOtpResponse;
use contexta_server::build_router;
use contexta_server::chats::BulkTwinToggleResponse;
use contexta_server::config::JwtConfig;
use contexta_server::contacts::{BlockUserResponse, ContactDto, DismissFraudAlertResponse};
use contexta_server::sms::{SmsError, SmsProvider};
use contexta_server::state::AppState;
use contexta_server::storage::LocalDiskStorage;
use contexta_server::twin::DeviceTokenResponse;
use contexta_server::ws::WsHub;
use http_body_util::BodyExt;
use rand::Rng;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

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
    db: PgPool,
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
            pool.clone(),
            sms.clone(),
            Arc::new(LocalDiskStorage::new(storage_dir.path())),
            WsHub::new(),
            JwtConfig::new("integration-test-jwt-secret-0123456789", 3600).expect("jwt config"),
        );

        Self {
            app: build_router(state),
            db: pool,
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

#[tokio::test]
#[ignore = "requires live postgres"]
async fn chats_contacts_twin_and_devices_flow() {
    let h = TestHarness::new().await;
    let (tok_a, user_a) = h.register_user("Alice", &random_username("alice_c")).await;
    let (tok_b, user_b) = h.register_user("Bob", &random_username("bob_c")).await;

    // 1. Direct chat creation is idempotent
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/chats",
            Some(&tok_a),
            Some(json!({
                "kind": "direct",
                "member_ids": [user_b.id]
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let direct1: ChatSummary = serde_json::from_value(body).expect("direct chat 1");
    assert_eq!(direct1.kind, ChatKind::Direct);
    assert_eq!(direct1.title, "Bob");

    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/chats",
            Some(&tok_b),
            Some(json!({
                "kind": "direct",
                "member_ids": [user_a.id]
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let direct2: ChatSummary = serde_json::from_value(body).expect("direct chat 2");
    assert_eq!(direct1.id, direct2.id);

    // 2. Group chat creation
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/chats",
            Some(&tok_a),
            Some(json!({
                "kind": "group",
                "title": "Launch Team",
                "description": "Stage 1 sync",
                "member_ids": [user_b.id]
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let group: ChatSummary = serde_json::from_value(body).expect("group chat");
    assert_eq!(group.kind, ChatKind::Group);
    assert_eq!(group.title, "Launch Team");

    // 3. Bulk toggle digital twin across both chats
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/chats/twin",
            Some(&tok_a),
            Some(json!({
                "chat_ids": [direct1.id, group.id],
                "enabled": true
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let toggled: BulkTwinToggleResponse = serde_json::from_value(body).expect("bulk twin");
    assert_eq!(toggled.updated, 2);

    // 4. List chats shows both with twin_enabled = true
    let (status, body) = h
        .send_json(Method::GET, "/api/v1/chats", Some(&tok_a), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let chats: Vec<ChatSummary> = serde_json::from_value(body).expect("chats list");
    assert_eq!(chats.len(), 2);
    assert!(chats.iter().all(|c| c.twin_enabled && !c.is_archived));

    // 5. Chat info returns peer profile + shared group
    let (status, body) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/chats/{}/info", direct1.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let info: ChatInfoDto = serde_json::from_value(body).expect("chat info");
    assert_eq!(info.peer_profile.expect("peer profile").id, user_b.id);
    assert_eq!(info.shared_groups.len(), 1);
    assert_eq!(info.shared_groups[0].id, group.id);

    // 6. Contacts + block user
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/contacts",
            Some(&tok_a),
            Some(json!({
                "contact_user_id": user_b.id,
                "nickname": "Bobby"
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let contact: ContactDto = serde_json::from_value(body).expect("contact");
    assert_eq!(contact.nickname.as_deref(), Some("Bobby"));
    assert!(!contact.is_blocked);

    let (status, body) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/users/{}/block", user_b.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let blocked: BlockUserResponse = serde_json::from_value(body).expect("blocked");
    assert!(blocked.blocked);

    // 7. Fraud alert dismissal
    let alert_id = Uuid::new_v4();
    sqlx::query!(
        r#"
        INSERT INTO fraud_alerts (id, user_id, chat_id, severity, category, reason, confidence)
        VALUES ($1, $2, $3, 'high', 'phishing', 'Suspicious link', 0.92)
        "#,
        alert_id,
        user_a.id,
        direct1.id
    )
    .execute(&h.db)
    .await
    .expect("seed fraud alert");

    let (status, body) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/fraud-alerts/{alert_id}/dismiss"),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let dismissed: DismissFraudAlertResponse = serde_json::from_value(body).expect("dismissed");
    assert!(dismissed.dismissed);

    // 8. Twin settings GET + PUT
    let (status, body) = h
        .send_json(Method::GET, "/api/v1/twin/settings", Some(&tok_a), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let initial_twin: TwinSettingsDto = serde_json::from_value(body).expect("initial twin");
    assert!(!initial_twin.enabled);
    assert_eq!(initial_twin.mode, TwinMode::Suggest);

    let (status, body) = h
        .send_json(
            Method::PUT,
            "/api/v1/twin/settings",
            Some(&tok_a),
            Some(json!({
                "enabled": true,
                "mode": "auto_reply",
                "persona_prompt": "Reply concisely",
                "active_from": "09:00",
                "active_until": "18:30",
                "auto_reply_delay_secs": 45
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let updated_twin: TwinSettingsDto = serde_json::from_value(body).expect("updated twin");
    assert!(updated_twin.enabled);
    assert_eq!(updated_twin.mode, TwinMode::AutoReply);
    assert_eq!(updated_twin.active_from.as_deref(), Some("09:00"));
    assert_eq!(updated_twin.active_until.as_deref(), Some("18:30"));
    assert_eq!(updated_twin.auto_reply_delay_secs, 45);

    // 9. Register FCM device token
    let fcm_token = format!("fcm-{}", Uuid::new_v4());
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/devices",
            Some(&tok_a),
            Some(json!({
                "platform": "android",
                "token": fcm_token
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let dev: DeviceTokenResponse = serde_json::from_value(body).expect("device token");
    assert_eq!(dev.platform, "android");
    assert_eq!(dev.token, fcm_token);

    // 10. Clear chat history & delete chat
    let (status, _) = h
        .send_json(
            Method::DELETE,
            &format!("/api/v1/chats/{}/history", group.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = h
        .send_json(
            Method::DELETE,
            &format!("/api/v1/chats/{}", group.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = h
        .send_json(Method::GET, "/api/v1/chats", Some(&tok_a), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let remaining: Vec<ChatSummary> = serde_json::from_value(body).expect("remaining chats");
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, direct1.id);
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn messages_attachments_search_and_memories_flow() {
    let h = TestHarness::new().await;
    let (tok_a, _user_a) = h.register_user("Alice", &random_username("alice_m")).await;
    let (tok_b, user_b) = h.register_user("Bob", &random_username("bob_m")).await;
    let (tok_c, _user_c) = h
        .register_user("Charlie", &random_username("charlie_m"))
        .await;

    // Create direct chat between A and B
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/chats",
            Some(&tok_a),
            Some(json!({ "kind": "direct", "member_ids": [user_b.id] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let chat: ChatSummary = serde_json::from_value(body).expect("direct chat");

    // 1. Send 3 messages and verify cursor pagination + unread count
    let unique_term = format!("quantum_{}", Uuid::new_v4().simple());
    let mut sent_ids = Vec::new();
    for i in 1..=3 {
        let text = if i == 2 {
            format!("Message {i} mentions {unique_term} and https://contexta.app/stage1")
        } else {
            format!("Message {i}")
        };
        let (status, body) = h
            .send_json(
                Method::POST,
                &format!("/api/v1/chats/{}/messages", chat.id),
                Some(&tok_a),
                Some(json!({ "text": text })),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
        let msg: MessageDto = serde_json::from_value(body).expect("sent message");
        sent_ids.push(msg.id);
    }

    // Non-member C cannot read chat messages
    let (status, _) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/chats/{}/messages", chat.id),
            Some(&tok_c),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Cursor pagination for B
    let (status, body) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/chats/{}/messages?limit=2", chat.id),
            Some(&tok_b),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let page1: Vec<MessageDto> = serde_json::from_value(body).expect("page 1");
    assert_eq!(page1.len(), 2);
    assert_eq!(page1[0].id, sent_ids[2]);
    assert_eq!(page1[1].id, sent_ids[1]);

    let (status, body) = h
        .send_json(
            Method::GET,
            &format!(
                "/api/v1/chats/{}/messages?limit=2&before_id={}",
                chat.id, page1[1].id
            ),
            Some(&tok_b),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let page2: Vec<MessageDto> = serde_json::from_value(body).expect("page 2");
    assert_eq!(page2.len(), 1);
    assert_eq!(page2[0].id, sent_ids[0]);

    // 2. Upload voice attachment via multipart & download with auth check
    let boundary = "----ContextaTestBoundary7MA4YWxkTrZu0gW";
    let voice_payload = b"OggS-test-voice-audio-bytes";
    let mut mp_body = Vec::new();
    mp_body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"kind\"\r\n\r\nvoice\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"duration_ms\"\r\n\r\n4200\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"note.ogg\"\r\nContent-Type: audio/ogg\r\n\r\n"
        )
        .as_bytes(),
    );
    mp_body.extend_from_slice(voice_payload);
    mp_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1/chats/{}/attachments", chat.id))
        .header(AUTHORIZATION, format!("Bearer {tok_a}"))
        .header(
            CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(mp_body))
        .unwrap();

    let resp = h.app.clone().oneshot(req).await.expect("upload resp");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let voice_msg: MessageDto = serde_json::from_slice(&bytes).expect("voice message");
    assert_eq!(voice_msg.kind, MessageKind::Voice);
    let attachment = voice_msg.attachment.expect("voice attachment");
    assert_eq!(attachment.duration_ms, Some(4200));
    assert_eq!(attachment.size_bytes, voice_payload.len() as u64);

    // Member B can download attachment
    let dl_req = Request::builder()
        .method(Method::GET)
        .uri(&attachment.url)
        .header(AUTHORIZATION, format!("Bearer {tok_b}"))
        .body(Body::empty())
        .unwrap();
    let dl_resp = h.app.clone().oneshot(dl_req).await.expect("download resp");
    assert_eq!(dl_resp.status(), StatusCode::OK);
    assert_eq!(
        dl_resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("audio/ogg")
    );
    let dl_bytes = dl_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(dl_bytes.as_ref(), voice_payload);

    // Non-member C cannot download attachment
    let unauth_dl = Request::builder()
        .method(Method::GET)
        .uri(&attachment.url)
        .header(AUTHORIZATION, format!("Bearer {tok_c}"))
        .body(Body::empty())
        .unwrap();
    let unauth_resp = h
        .app
        .clone()
        .oneshot(unauth_dl)
        .await
        .expect("unauth download");
    assert_eq!(unauth_resp.status(), StatusCode::NOT_FOUND);

    // 3. Exact quoted search and semantic baseline search
    let (status, body) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/search?q=%22{unique_term}%22&chat_id={}", chat.id),
            Some(&tok_b),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let exact_res: SearchResponseDto = serde_json::from_value(body).expect("exact search");
    assert_eq!(exact_res.mode, SearchQueryMode::Exact);
    assert!(exact_res.ai_answer.is_none());
    assert_eq!(exact_res.results.len(), 1);
    assert_eq!(exact_res.results[0].message.id, sent_ids[1]);

    let (status, body) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/search?q={unique_term}"),
            Some(&tok_b),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let sem_res: SearchResponseDto = serde_json::from_value(body).expect("semantic search");
    assert_eq!(sem_res.mode, SearchQueryMode::Semantic);
    assert!(sem_res.ai_answer.is_none());
    assert_eq!(sem_res.results.len(), 1);

    // 4. Toggle memory item done via PATCH /api/v1/memories/{id}
    let memory_id = Uuid::new_v4();
    sqlx::query!(
        r#"
        INSERT INTO chat_memories (id, chat_id, source_message_id, kind, content, is_done)
        VALUES ($1, $2, $3, 'task', 'Deploy Stage 1 backend', FALSE)
        "#,
        memory_id,
        chat.id,
        sent_ids[1]
    )
    .execute(&h.db)
    .await
    .expect("seed memory");

    let (status, body) = h
        .send_json(
            Method::PATCH,
            &format!("/api/v1/memories/{memory_id}"),
            Some(&tok_b),
            Some(json!({ "is_done": true })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let updated_mem: MemoryItemDto = serde_json::from_value(body).expect("updated memory");
    assert!(updated_mem.is_done);

    // Non-member C cannot toggle memory
    let (status, _) = h
        .send_json(
            Method::PATCH,
            &format!("/api/v1/memories/{memory_id}"),
            Some(&tok_c),
            Some(json!({ "is_done": false })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
