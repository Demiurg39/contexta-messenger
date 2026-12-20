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
    ChatInfoDto, ChatKind, ChatSummary, ConnectionState, MemoryItemDto, MessageDto, MessageKind,
    SearchQueryMode, SearchResponseDto, ServerEvent, TwinMode, TwinSettingsDto, UserProfile,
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
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use rand::Rng;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tempfile::TempDir;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as WsMessage;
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
    assert_eq!(exact_res.results[0].chat_title, "Alice");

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

#[tokio::test]
#[ignore = "requires live postgres"]
async fn websocket_e2e_rest_message_broadcasts_to_peer() {
    let h = TestHarness::new().await;
    let (tok_a, _user_a) = h.register_user("Alice", &random_username("alice_ws")).await;
    let (tok_b, user_b) = h.register_user("Bob", &random_username("bob_ws")).await;

    // Create direct chat between User A and User B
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

    // Spin up Axum router on an ephemeral local port
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind port 0");
    let addr = listener.local_addr().expect("local addr");
    let server_app = h.app.clone();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, server_app).await;
    });

    // User A connects via `?token=...` query parameter
    let ws_url_a = format!("ws://{addr}/ws?token={tok_a}");
    let (mut ws_a, _) = tokio_tungstenite::connect_async(&ws_url_a)
        .await
        .expect("connect ws A");

    // User B connects via `Authorization: Bearer <token>` header
    let mut req_b = format!("ws://{addr}/ws")
        .into_client_request()
        .expect("build ws B request");
    req_b.headers_mut().insert(
        AUTHORIZATION,
        format!("Bearer {tok_b}").parse().expect("header value"),
    );
    let (mut ws_b, _) = tokio_tungstenite::connect_async(req_b)
        .await
        .expect("connect ws B");

    // Both receive initial ConnectionStateChanged::Connected
    let init_a = tokio::time::timeout(std::time::Duration::from_secs(5), ws_a.next())
        .await
        .expect("timeout ws A init")
        .expect("frame A")
        .expect("ok frame A");
    let ev_a: ServerEvent =
        serde_json::from_str(init_a.to_text().expect("text frame A")).expect("parse init event A");
    assert_eq!(
        ev_a,
        ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Connected,
        }
    );

    let init_b = tokio::time::timeout(std::time::Duration::from_secs(5), ws_b.next())
        .await
        .expect("timeout ws B init")
        .expect("frame B")
        .expect("ok frame B");
    let ev_b: ServerEvent =
        serde_json::from_str(init_b.to_text().expect("text frame B")).expect("parse init event B");
    assert_eq!(
        ev_b,
        ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Connected,
        }
    );

    // Heartbeat ping/pong check (ignore any interleaved PresenceChanged notifications).
    ws_b.send(WsMessage::Ping(b"hb".to_vec().into()))
        .await
        .expect("send ping");
    let mut got_pong = false;
    for _ in 0..4 {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(5), ws_b.next())
            .await
            .expect("timeout pong")
            .expect("pong frame")
            .expect("ok pong");
        if matches!(frame, WsMessage::Pong(_)) {
            got_pong = true;
            break;
        }
        if let WsMessage::Text(txt) = frame {
            let ev: ServerEvent = serde_json::from_str(&txt).expect("parse interleaved event");
            assert!(
                matches!(ev, ServerEvent::PresenceChanged { .. }),
                "unexpected frame before Pong: {ev:?}"
            );
        }
    }
    assert!(got_pong, "expected Pong frame");

    // User A sends a message via REST
    let (status, body) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/chats/{}/messages", chat.id),
            Some(&tok_a),
            Some(json!({ "text": "Hello Bob over WebSocket!" })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let sent_msg: MessageDto = serde_json::from_value(body).expect("sent msg");

    // User B receives ServerEvent::MessageReceived over WebSocket
    let mut got_message = false;
    for _ in 0..4 {
        let msg_frame = tokio::time::timeout(std::time::Duration::from_secs(5), ws_b.next())
            .await
            .expect("timeout ws B message")
            .expect("frame")
            .expect("ok frame");
        let received_event: ServerEvent =
            serde_json::from_str(msg_frame.to_text().expect("json text frame"))
                .expect("parse ServerEvent");
        match received_event {
            ServerEvent::MessageReceived { message } => {
                assert_eq!(message.id, sent_msg.id);
                assert_eq!(message.chat_id, chat.id);
                assert_eq!(message.text.as_deref(), Some("Hello Bob over WebSocket!"));
                got_message = true;
                break;
            }
            ServerEvent::PresenceChanged { .. } => continue,
            other => panic!("expected MessageReceived, got {other:?}"),
        }
    }
    assert!(got_message, "expected MessageReceived event");

    let _ = ws_a.close(None).await;
    let _ = ws_b.close(None).await;
    server_handle.abort();
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn create_chat_broadcasts_chat_created_to_creator_and_peer() {
    let h = TestHarness::new().await;
    let (tok_a, _user_a) = h.register_user("Alice", &random_username("alice_cc")).await;
    let (tok_b, user_b) = h.register_user("Bob", &random_username("bob_cc")).await;

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind port 0");
    let addr = listener.local_addr().expect("local addr");
    let server_app = h.app.clone();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, server_app).await;
    });

    let (mut ws_a, _) = tokio_tungstenite::connect_async(&format!("ws://{addr}/ws?token={tok_a}"))
        .await
        .expect("connect ws A");
    let (mut ws_b, _) = tokio_tungstenite::connect_async(&format!("ws://{addr}/ws?token={tok_b}"))
        .await
        .expect("connect ws B");

    // Drain initial Connected frames
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), ws_a.next()).await;
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), ws_b.next()).await;

    // Alice creates a direct chat with Bob
    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/chats",
            Some(&tok_a),
            Some(json!({ "kind": "direct", "member_ids": [user_b.id] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let created: ChatSummary = serde_json::from_value(body).expect("direct chat");
    assert_eq!(created.title, "Bob");

    // Creator receives ChatCreated with peer title "Bob"
    let frame_a = tokio::time::timeout(std::time::Duration::from_secs(5), ws_a.next())
        .await
        .expect("timeout ws A ChatCreated")
        .expect("frame A")
        .expect("ok frame A");
    let ev_a: ServerEvent =
        serde_json::from_str(frame_a.to_text().expect("text A")).expect("parse ev A");
    match ev_a {
        ServerEvent::ChatCreated { chat } => {
            assert_eq!(chat.id, created.id);
            assert_eq!(chat.title, "Bob");
        }
        other => panic!("expected ChatCreated for creator, got {other:?}"),
    }

    // Peer receives ChatCreated with creator title "Alice"
    let frame_b = tokio::time::timeout(std::time::Duration::from_secs(5), ws_b.next())
        .await
        .expect("timeout ws B ChatCreated")
        .expect("frame B")
        .expect("ok frame B");
    let ev_b: ServerEvent =
        serde_json::from_str(frame_b.to_text().expect("text B")).expect("parse ev B");
    match ev_b {
        ServerEvent::ChatCreated { chat } => {
            assert_eq!(chat.id, created.id);
            assert_eq!(chat.title, "Alice");
        }
        other => panic!("expected ChatCreated for peer, got {other:?}"),
    }

    let _ = ws_a.close(None).await;
    let _ = ws_b.close(None).await;
    server_handle.abort();
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn auto_prunes_empty_threads_on_unlink_and_delete() {
    let h = TestHarness::new().await;
    let (tok_a, _user_a) = h
        .register_user("Alice", &random_username("alice_prn"))
        .await;
    let (_tok_b, user_b) = h.register_user("Bob", &random_username("bob_prn")).await;

    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/chats",
            Some(&tok_a),
            Some(json!({ "kind": "direct", "member_ids": [user_b.id] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let chat: ChatSummary = serde_json::from_value(body).expect("chat");

    // Create two threads directly in Postgres and attach one message to each.
    let thread_unlink = Uuid::new_v4();
    let thread_delete = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO threads (id, chat_id, title, color_idx, message_count) VALUES ($1, $2, 'Unlink Me', 0, 1)",
        thread_unlink,
        chat.id
    )
    .execute(&h.db)
    .await
    .expect("insert thread_unlink");
    sqlx::query!(
        "INSERT INTO threads (id, chat_id, title, color_idx, message_count) VALUES ($1, $2, 'Delete Me', 1, 1)",
        thread_delete,
        chat.id
    )
    .execute(&h.db)
    .await
    .expect("insert thread_delete");

    let (s1, m1_body) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/chats/{}/messages", chat.id),
            Some(&tok_a),
            Some(json!({ "text": "Message in unlink thread", "thread_id": thread_unlink })),
        )
        .await;
    assert_eq!(s1, StatusCode::CREATED);
    let msg_unlink: MessageDto = serde_json::from_value(m1_body).expect("msg_unlink");

    let (s2, m2_body) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/chats/{}/messages", chat.id),
            Some(&tok_a),
            Some(json!({ "text": "Message in delete thread", "thread_id": thread_delete })),
        )
        .await;
    assert_eq!(s2, StatusCode::CREATED);
    let msg_delete: MessageDto = serde_json::from_value(m2_body).expect("msg_delete");

    // Both threads appear with live message_count == 1
    let (st, threads_body) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/chats/{}/threads", chat.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let threads: Vec<contexta_common::ThreadDto> =
        serde_json::from_value(threads_body).expect("threads");
    assert_eq!(threads.len(), 2);

    // Unlink msg_unlink -> thread_unlink must be deleted from Postgres
    let (su, _) = h
        .send_json(
            Method::PATCH,
            &format!("/api/v1/messages/{}/thread", msg_unlink.id),
            Some(&tok_a),
            Some(json!({ "thread_id": null })),
        )
        .await;
    assert_eq!(su, StatusCode::OK);

    let remaining_unlink = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!" FROM threads WHERE id = $1"#,
        thread_unlink
    )
    .fetch_one(&h.db)
    .await
    .expect("count thread_unlink");
    assert_eq!(remaining_unlink, 0, "empty thread must be pruned on unlink");

    // Delete msg_delete -> thread_delete must be deleted from Postgres
    let (sd, _) = h
        .send_json(
            Method::DELETE,
            &format!("/api/v1/messages/{}", msg_delete.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(sd, StatusCode::NO_CONTENT);

    let remaining_delete = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!" FROM threads WHERE id = $1"#,
        thread_delete
    )
    .fetch_one(&h.db)
    .await
    .expect("count thread_delete");
    assert_eq!(remaining_delete, 0, "empty thread must be pruned on delete");

    // GET /threads now returns empty list (no ghost threads)
    let (st2, threads_body2) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/chats/{}/threads", chat.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(st2, StatusCode::OK);
    let threads2: Vec<contexta_common::ThreadDto> =
        serde_json::from_value(threads_body2).expect("threads2");
    assert!(threads2.is_empty());
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn persists_twin_needs_owner_handoff_and_clears_on_dismiss_or_reply() {
    let h = TestHarness::new().await;
    let (tok_a, user_a) = h.register_user("Amir", &random_username("amir_ho")).await;
    let (_tok_b, user_b) = h
        .register_user("Angelina", &random_username("ang_ho"))
        .await;

    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/chats",
            Some(&tok_a),
            Some(json!({ "kind": "direct", "member_ids": [user_b.id] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let chat: ChatSummary = serde_json::from_value(body).expect("chat");
    let trigger_msg_id = Uuid::new_v4();

    // Simulate offline Twin persisting handoff on owner's chat_members row.
    sqlx::query!(
        r#"
        UPDATE chat_members
        SET needs_owner_message_id = $3,
            needs_owner_reason = $4,
            needs_owner_at = NOW()
        WHERE chat_id = $1 AND user_id = $2
        "#,
        chat.id,
        user_a.id,
        trigger_msg_id,
        "Peer asked how the dog bite happened — missing from context"
    )
    .execute(&h.db)
    .await
    .expect("persist handoff");

    // GET /api/v1/chats must immediately return the persisted handoff for offline owner.
    let (s1, list_body) = h
        .send_json(Method::GET, "/api/v1/chats", Some(&tok_a), None)
        .await;
    assert_eq!(s1, StatusCode::OK);
    let list: Vec<ChatSummary> = serde_json::from_value(list_body).expect("chats");
    let found = list.iter().find(|c| c.id == chat.id).expect("chat present");
    assert_eq!(
        found.needs_owner_reason.as_deref(),
        Some("Peer asked how the dog bite happened — missing from context")
    );
    assert_eq!(found.needs_owner_message_id, Some(trigger_msg_id));

    // Dismissing via POST /api/v1/chats/{id}/handoff/dismiss clears it.
    let (sd, _) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/chats/{}/handoff/dismiss", chat.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(sd, StatusCode::NO_CONTENT);

    let (_, list_after_dismiss) = h
        .send_json(Method::GET, "/api/v1/chats", Some(&tok_a), None)
        .await;
    let list2: Vec<ChatSummary> = serde_json::from_value(list_after_dismiss).expect("chats2");
    assert!(list2
        .iter()
        .find(|c| c.id == chat.id)
        .unwrap()
        .needs_owner_reason
        .is_none());

    // Persist again and verify sending a reply clears it automatically.
    sqlx::query!(
        r#"
        UPDATE chat_members
        SET needs_owner_message_id = $3,
            needs_owner_reason = 'Needs personal reply',
            needs_owner_at = NOW()
        WHERE chat_id = $1 AND user_id = $2
        "#,
        chat.id,
        user_a.id,
        trigger_msg_id
    )
    .execute(&h.db)
    .await
    .expect("re-persist handoff");

    let (sm, _) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/chats/{}/messages", chat.id),
            Some(&tok_a),
            Some(json!({ "text": "Here is the story!" })),
        )
        .await;
    assert_eq!(sm, StatusCode::CREATED);

    let (_, list_after_reply) = h
        .send_json(Method::GET, "/api/v1/chats", Some(&tok_a), None)
        .await;
    let list3: Vec<ChatSummary> = serde_json::from_value(list_after_reply).expect("chats3");
    assert!(list3
        .iter()
        .find(|c| c.id == chat.id)
        .unwrap()
        .needs_owner_reason
        .is_none());
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn block_user_rejects_direct_messages_dismisses_fraud_alerts_and_unblocks_cleanly() {
    let h = TestHarness::new().await;
    let (tok_a, user_a) = h.register_user("Amir", &random_username("amir_blk")).await;
    let (tok_b, user_b) = h
        .register_user("Scammer", &random_username("scam_blk"))
        .await;

    let (status, body) = h
        .send_json(
            Method::POST,
            "/api/v1/chats",
            Some(&tok_a),
            Some(json!({ "kind": "direct", "member_ids": [user_b.id] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let chat: ChatSummary = serde_json::from_value(body).expect("chat");

    // Seed an active fraud alert for Amir in this direct chat.
    sqlx::query!(
        r#"
        INSERT INTO fraud_alerts (user_id, chat_id, severity, category, reason, confidence, is_dismissed)
        VALUES ($1, $2, 'critical', 'otp_theft', 'SMS OTP theft', 0.95, FALSE)
        "#,
        user_a.id,
        chat.id
    )
    .execute(&h.db)
    .await
    .expect("insert fraud alert");

    // Amir blocks Scammer.
    let (sb, blk_body) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/users/{}/block", user_b.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(sb, StatusCode::OK);
    assert_eq!(blk_body["blocked"], true);

    // Active fraud alerts in that chat must be automatically dismissed.
    let (sf, alerts_body) = h
        .send_json(
            Method::GET,
            &format!("/api/v1/chats/{}/fraud-alerts", chat.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(sf, StatusCode::OK);
    let alerts: Vec<contexta_common::FraudAlertDto> =
        serde_json::from_value(alerts_body).expect("alerts");
    assert!(
        alerts.is_empty(),
        "blocking user must dismiss chat fraud alerts"
    );

    // ChatSummary must reflect is_blocked == true.
    let (_, chats_body) = h
        .send_json(Method::GET, "/api/v1/chats", Some(&tok_a), None)
        .await;
    let chats_list: Vec<ChatSummary> = serde_json::from_value(chats_body).expect("chats");
    assert!(
        chats_list
            .iter()
            .find(|c| c.id == chat.id)
            .unwrap()
            .is_blocked
    );

    // Both Amir and Scammer receive 403 Forbidden when trying to message in the blocked direct chat.
    let (sm_a, _) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/chats/{}/messages", chat.id),
            Some(&tok_a),
            Some(json!({ "text": "Hello?" })),
        )
        .await;
    assert_eq!(sm_a, StatusCode::FORBIDDEN);

    let (sm_b, _) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/chats/{}/messages", chat.id),
            Some(&tok_b),
            Some(json!({ "text": "Send OTP!" })),
        )
        .await;
    assert_eq!(sm_b, StatusCode::FORBIDDEN);

    // Unblocking via DELETE /api/v1/users/{id}/block restores messaging.
    let (su, unblk_body) = h
        .send_json(
            Method::DELETE,
            &format!("/api/v1/users/{}/block", user_b.id),
            Some(&tok_a),
            None,
        )
        .await;
    assert_eq!(su, StatusCode::OK);
    assert_eq!(unblk_body["blocked"], false);

    let (sm_after, _) = h
        .send_json(
            Method::POST,
            &format!("/api/v1/chats/{}/messages", chat.id),
            Some(&tok_a),
            Some(json!({ "text": "Unblocked now" })),
        )
        .await;
    assert_eq!(sm_after, StatusCode::CREATED);
}
