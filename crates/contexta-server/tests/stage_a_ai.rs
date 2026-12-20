//! Live PostgreSQL integration tests for Stage A: Presence/Typing ref-counting,
//! SQL cross-chat `visibility = 'shareable'` isolation, Unified Session Digest
//! (all-history thread matching, small-talk filtering, valid title preservation),
//! `twin_feedback` 10-entry reflection cadence, and `TwinNeedsOwner` handoff.
//!
//! Marked `#[ignore = "requires live postgres"]` so `nix flake check` passes offline.
//! Execute locally with: `nix develop -c cargo nextest run --workspace --run-ignored all`

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::header::AUTHORIZATION;
use axum::http::{Method, Request, StatusCode};
use contexta_common::{
    ChatSummary, ClientEvent, ConnectionState, MemoryVisibility, ServerEvent, TwinFeedbackOutcome,
    UserProfile,
};
use contexta_server::ai::providers::MockAiProvider;
use contexta_server::ai::session::digest_chat_session;
use contexta_server::ai::twin::{
    fetch_cross_chat_shareable_memories, process_digital_twin, run_style_reflection,
};
use contexta_server::ai::worker::{create_job_channel, AiJob};
use contexta_server::ai::AiServices;
use contexta_server::auth::issue_jwt;
use contexta_server::build_router;
use contexta_server::config::{AiConfig, JwtConfig};
use contexta_server::contacts::ContactDto;
use contexta_server::messages;
use contexta_server::sms::ConsoleSmsProvider;
use contexta_server::state::AppState;
use contexta_server::storage::LocalDiskStorage;
use contexta_server::twin::SuggestTwinDraftResponse;
use contexta_server::twin_feedback::TwinFeedbackResponse;
use contexta_server::ws::WsHub;
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use pgvector::Vector;
use rand::Rng;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use tempfile::TempDir;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tower::ServiceExt;
use uuid::Uuid;

async fn setup_state(mock: MockAiProvider) -> (AppState, TempDir) {
    let _ = dotenvy::dotenv();
    let db_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://contexta:contexta@localhost:5432/contexta".to_owned());
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&db_url)
        .await
        .expect("connect postgres");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrate");

    let dir = TempDir::new().expect("tempdir");
    let shared_mock = Arc::new(mock);
    let ai_cfg = AiConfig {
        enabled: true,
        api_key: Some("mock-key".to_owned()),
        twin_debounce_ms: 15,
        twin_offline_delay_secs: 0,
        session_idle_secs: 2,
        session_offline_secs: 1,
        session_max_messages: 15,
        ..AiConfig::default()
    };
    let ai = AiServices::new(
        shared_mock.clone(),
        shared_mock.clone(),
        shared_mock,
        ai_cfg,
    );

    let state = AppState::new(
        pool,
        Arc::new(ConsoleSmsProvider),
        Arc::new(LocalDiskStorage::new(dir.path())),
        WsHub::new(),
        JwtConfig::new("stage-a-test-jwt-secret-0123456789", 3600).expect("jwt"),
    )
    .with_ai(ai);

    (state, dir)
}

async fn seed_user(state: &AppState, first_name: &str, gender: &str) -> (Uuid, String, String) {
    let mut rng = rand::rng();
    let suffix = rng.random_range(100_000_000u64..999_999_999);
    let phone = format!("+15{suffix}");
    let username = format!("u_{}_{suffix}", first_name.to_ascii_lowercase());
    let id = sqlx::query!(
        r#"
        INSERT INTO users (phone, first_name, display_name, username, gender, is_profile_complete)
        VALUES ($1, $2, $2, $3, $4, TRUE)
        RETURNING id
        "#,
        phone,
        first_name,
        username,
        gender
    )
    .fetch_one(&state.db)
    .await
    .expect("insert user")
    .id;

    let token = issue_jwt(id, &state.jwt).expect("issue jwt");
    (id, token, username)
}

async fn seed_direct_chat(state: &AppState, u1: Uuid, u2: Uuid) -> Uuid {
    let chat_id = sqlx::query!(
        "INSERT INTO chats (kind, created_by) VALUES ('direct', $1) RETURNING id",
        u1
    )
    .fetch_one(&state.db)
    .await
    .expect("insert chat")
    .id;

    sqlx::query!(
        "INSERT INTO chat_members (chat_id, user_id) VALUES ($1, $2), ($1, $3)",
        chat_id,
        u1,
        u2
    )
    .execute(&state.db)
    .await
    .expect("insert members");

    chat_id
}

async fn send_authed_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(AUTHORIZATION, format!("Bearer {token}"));
    let req = if let Some(json_body) = body {
        builder = builder.header("content-type", "application/json");
        builder
            .body(Body::from(serde_json::to_vec(&json_body).unwrap()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let resp = app.clone().oneshot(req).await.expect("oneshot");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, parsed)
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn presence_typing_and_ref_counting_e2e() {
    let (state, _dir) = setup_state(MockAiProvider::new()).await;
    let (ai_tx, mut ai_rx) = create_job_channel();
    let state = state.with_ai_queue(ai_tx);
    let app = build_router(state.clone());

    let (alice_id, alice_tok, alice_uname) = seed_user(&state, "Alice", "female").await;
    let (bob_id, bob_tok, _bob_uname) = seed_user(&state, "Bob", "male").await;
    let chat_id = seed_direct_chat(&state, alice_id, bob_id).await;

    // Add Alice as Bob's contact so we can also check GET /api/v1/contacts presence
    sqlx::query!(
        "INSERT INTO contacts (owner_id, contact_user_id) VALUES ($1, $2)",
        bob_id,
        alice_id
    )
    .execute(&state.db)
    .await
    .unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();
    let server_app = app.clone();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, server_app).await;
    });

    // Connect Bob first
    let (mut ws_b, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws?token={bob_tok}"))
        .await
        .expect("connect ws bob");
    let init_b = ws_b.next().await.unwrap().unwrap();
    let ev_b: ServerEvent = serde_json::from_str(init_b.to_text().unwrap()).unwrap();
    assert_eq!(
        ev_b,
        ServerEvent::ConnectionStateChanged {
            state: ConnectionState::Connected,
        }
    );

    // Connect Alice device 1 -> Bob receives PresenceChanged { is_online: true }
    let (mut ws_a1, _) =
        tokio_tungstenite::connect_async(format!("ws://{addr}/ws?token={alice_tok}"))
            .await
            .expect("connect ws alice 1");
    let _ = ws_a1.next().await;

    let pres_on_frame = tokio::time::timeout(Duration::from_secs(3), ws_b.next())
        .await
        .expect("presence online timeout")
        .unwrap()
        .unwrap();
    let pres_on: ServerEvent = serde_json::from_str(pres_on_frame.to_text().unwrap()).unwrap();
    assert!(
        matches!(
            pres_on,
            ServerEvent::PresenceChanged {
                user_id,
                is_online: true,
                last_seen_at: Some(_),
            } if user_id == alice_id
        ),
        "expected online PresenceChanged with fresh last_seen_at, got {pres_on:?}"
    );

    // Connect Alice device 2 -> ref-count = 2 (no duplicate online broadcast)
    let (mut ws_a2, _) =
        tokio_tungstenite::connect_async(format!("ws://{addr}/ws?token={alice_tok}"))
            .await
            .expect("connect ws alice 2");
    let _ = ws_a2.next().await;
    assert_eq!(state.ws.active_connection_count(alice_id).await, 2);

    // Verify GET /api/v1/chats, GET /api/v1/contacts, and GET /api/v1/users/lookup reflect is_online=true
    let (st, chats_body) =
        send_authed_json(&app, Method::GET, "/api/v1/chats", &bob_tok, None).await;
    assert_eq!(st, StatusCode::OK);
    let chats_list: Vec<ChatSummary> = serde_json::from_value(chats_body).unwrap();
    assert!(
        chats_list.iter().any(|c| c.id == chat_id && c.is_online),
        "GET /api/v1/chats must report direct peer is_online=true"
    );

    let (st, contacts_body) =
        send_authed_json(&app, Method::GET, "/api/v1/contacts", &bob_tok, None).await;
    assert_eq!(st, StatusCode::OK);
    let contacts_list: Vec<ContactDto> = serde_json::from_value(contacts_body).unwrap();
    assert!(
        contacts_list
            .iter()
            .any(|c| c.contact_user_id == alice_id && c.profile.is_online),
        "GET /api/v1/contacts must report contact is_online=true"
    );

    let (st, lookup_body) = send_authed_json(
        &app,
        Method::GET,
        &format!("/api/v1/users/lookup?q=@{alice_uname}"),
        &bob_tok,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let looked_up: UserProfile = serde_json::from_value(lookup_body).unwrap();
    assert!(looked_up.is_online);

    // Alice sends ClientEvent::Typing over WS -> Bob receives TypingChanged + AI worker receives TypingActivity
    let typing_json = serde_json::to_string(&ClientEvent::Typing {
        chat_id,
        is_typing: true,
    })
    .unwrap();
    ws_a1
        .send(WsMessage::Text(typing_json.into()))
        .await
        .expect("send typing");

    let typing_frame = tokio::time::timeout(Duration::from_secs(3), ws_b.next())
        .await
        .expect("typing timeout")
        .unwrap()
        .unwrap();
    let typing_ev: ServerEvent = serde_json::from_str(typing_frame.to_text().unwrap()).unwrap();
    assert_eq!(
        typing_ev,
        ServerEvent::TypingChanged {
            chat_id,
            user_id: alice_id,
            is_typing: true,
        }
    );

    let ai_job = tokio::time::timeout(Duration::from_secs(2), ai_rx.recv())
        .await
        .expect("ai typing job timeout")
        .expect("ai job");
    assert_eq!(
        ai_job,
        AiJob::TypingActivity {
            chat_id,
            user_id: alice_id,
            is_typing: true,
        }
    );

    // Close Alice device 1 -> Alice MUST remain online (device 2 still connected)
    let _ = ws_a1.close(None).await;
    drop(ws_a1);
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert!(state.ws.is_user_online(alice_id).await);
    assert_eq!(state.ws.active_connection_count(alice_id).await, 1);

    // Close Alice device 2 -> Bob receives PresenceChanged { is_online: false, last_seen_at: Some(_) }
    let _ = ws_a2.close(None).await;
    drop(ws_a2);

    let pres_off_frame = tokio::time::timeout(Duration::from_secs(3), ws_b.next())
        .await
        .expect("presence offline timeout")
        .unwrap()
        .unwrap();
    let pres_off: ServerEvent = serde_json::from_str(pres_off_frame.to_text().unwrap()).unwrap();
    match pres_off {
        ServerEvent::PresenceChanged {
            user_id,
            is_online,
            last_seen_at,
        } => {
            assert_eq!(user_id, alice_id);
            assert!(!is_online);
            assert!(last_seen_at.is_some());
        }
        other => panic!("expected PresenceChanged offline, got {other:?}"),
    }

    let offline_job = tokio::time::timeout(Duration::from_secs(2), ai_rx.recv())
        .await
        .expect("ai offline job timeout")
        .expect("ai offline job");
    assert_eq!(offline_job, AiJob::UserWentOffline { user_id: alice_id });
    assert!(state.ws.offline_since(alice_id).await.is_some());

    let _ = ws_b.close(None).await;
    server.abort();
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn sql_cross_chat_visibility_isolation_never_leaks_secret_or_chat_only() {
    let (state, _dir) = setup_state(MockAiProvider::new()).await;
    let (owner_id, _, _) = seed_user(&state, "Owner", "male").await;
    let (peer_a, _, _) = seed_user(&state, "PeerA", "female").await;
    let (peer_b, _, _) = seed_user(&state, "PeerB", "male").await;

    let chat_a = seed_direct_chat(&state, owner_id, peer_a).await;
    let chat_b = seed_direct_chat(&state, owner_id, peer_b).await;

    // Insert 3 memories in Chat A with different visibilities, plus 1 shareable memory in Chat B.
    sqlx::query!(
        r#"
        INSERT INTO chat_memories (chat_id, kind, content, visibility)
        VALUES
            ($1, 'fact', 'СЕКРЕТ: Пин-код от сейфа 9481', 'secret'),
            ($1, 'fact', 'Приватная деталь только для чата A', 'chat_only'),
            ($1, 'fact', 'Буду в офисе во вторник с 10:00', 'shareable'),
            ($2, 'fact', 'Публичный факт из текущего чата B', 'shareable')
        "#,
        chat_a,
        chat_b
    )
    .execute(&state.db)
    .await
    .unwrap();

    let cross_chat = fetch_cross_chat_shareable_memories(&state.db, owner_id, chat_b)
        .await
        .expect("query cross chat shareable memories");

    assert_eq!(
        cross_chat.len(),
        1,
        "only shareable memories from OTHER chats may be returned"
    );
    assert_eq!(cross_chat[0].content, "Буду в офисе во вторник с 10:00");
    assert!(
        cross_chat.iter().all(|m| !m.content.contains("9481")),
        "secret memory must never be returned by SQL cross-chat query"
    );
    assert!(
        cross_chat.iter().all(|m| !m.content.contains("чата A")),
        "chat_only memory must never be returned by SQL cross-chat query"
    );
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn session_digest_preserves_valid_titles_matches_old_threads_and_skips_small_talk() {
    let mock_base = MockAiProvider::new().with_topic_axis("диплом", 0);
    let (base_state, _dir) = setup_state(mock_base).await;
    let (alice, _, _) = seed_user(&base_state, "Alice", "female").await;
    let (bob, _, _) = seed_user(&base_state, "Bob", "male").await;
    let chat_id = seed_direct_chat(&base_state, alice, bob).await;

    // Seed an existing 10-day-old thread (well beyond old 24h cutoff) with a valid title.
    let mut diploma_vec = vec![0.0f32; 384];
    diploma_vec[0] = 1.0;
    let old_thread_id = sqlx::query!(
        r#"
        INSERT INTO threads (chat_id, title, summary, centroid, color_idx, message_count, updated_at, last_message_at)
        VALUES ($1, 'Подготовка диплома', 'Работа над слайдами и текстом диплома', $2, 0, 2, NOW() - INTERVAL '10 days', NOW() - INTERVAL '10 days')
        RETURNING id
        "#,
        chat_id,
        Vector::from(diploma_vec) as Vector
    )
    .fetch_one(&base_state.db)
    .await
    .unwrap()
    .id;

    let msg_hi = sqlx::query!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', 'привет, как дела?') RETURNING id",
        chat_id,
        alice
    )
    .fetch_one(&base_state.db)
    .await
    .unwrap()
    .id;

    let msg_diploma = sqlx::query!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', 'Вернёмся к дипломной презентации, сдача в пятницу. Только никому не говори, я переживаю за комиссию.') RETURNING id",
        chat_id,
        alice
    )
    .fetch_one(&base_state.db)
    .await
    .unwrap()
    .id;

    // Configure deterministic Unified Session Digest response
    let digest_json = json!({
        "thread_assignments": [
            { "message_id": msg_hi, "thread_id": old_thread_id, "new_thread": null },
            { "message_id": msg_diploma, "thread_id": old_thread_id, "new_thread": null }
        ],
        "memories": [
            {
                "kind": "fact",
                "content": "Алиса переживает за комиссию по диплому",
                "visibility": "shareable",
                "source_message_id": msg_diploma
            },
            {
                "kind": "deadline",
                "content": "Сдача дипломной презентации в пятницу",
                "visibility": "chat_only",
                "source_message_id": msg_diploma
            }
        ],
        "relationship_updates": [
            {
                "user_id": alice,
                "peer_id": bob,
                "role_label": "classmate",
                "formality": "casual",
                "tone_notes": "Общаются на ты по учёбе"
            }
        ]
    });

    let mock = MockAiProvider::new()
        .with_topic_axis("диплом", 0)
        .with_json_response("Unified Session Digest", digest_json);
    let shared_mock = Arc::new(mock);
    let state = base_state.clone().with_ai(AiServices::new(
        shared_mock.clone(),
        shared_mock.clone(),
        shared_mock,
        base_state.ai.config.clone(),
    ));

    digest_chat_session(&state, chat_id, vec![msg_hi, msg_diploma]).await;

    // 1. Small talk MUST remain thread_id = NULL even if LLM tries to assign it.
    let m_hi = sqlx::query!("SELECT thread_id FROM messages WHERE id = $1", msg_hi)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(m_hi.thread_id, None, "small talk must remain uncategorized");

    // 2. Returning message attaches to the 10-day-old thread and preserves its valid title.
    let m_dip = sqlx::query!("SELECT thread_id FROM messages WHERE id = $1", msg_diploma)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(m_dip.thread_id, Some(old_thread_id));

    let thread_row = sqlx::query!(
        "SELECT title, message_count FROM threads WHERE id = $1",
        old_thread_id
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(thread_row.title, "Подготовка диплома");
    assert_eq!(thread_row.message_count, 3);

    // 3. Secret cue in source message ("никому не говори") forces visibility='secret' even though LLM returned 'shareable'.
    let memories = sqlx::query!(
        "SELECT content, visibility FROM chat_memories WHERE chat_id = $1",
        chat_id
    )
    .fetch_all(&state.db)
    .await
    .unwrap();
    assert_eq!(memories.len(), 2);
    let secret_mem = memories
        .iter()
        .find(|m| m.content.contains("комиссию"))
        .expect("secret memory inserted");
    assert_eq!(
        MemoryVisibility::from_str_lossy(&secret_mem.visibility),
        MemoryVisibility::Secret
    );

    // 4. Relationship context upserted.
    let rel = sqlx::query!(
        "SELECT role_label, formality, tone_notes FROM relationship_contexts WHERE user_id = $1 AND peer_id = $2",
        alice,
        bob
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(rel.role_label, "classmate");
    assert_eq!(rel.formality, "casual");
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn twin_feedback_endpoint_and_style_reflection_cadence() {
    let mock = MockAiProvider::new().with_json_response(
        "style coach",
        json!({
            "style_rules": "- Пиши коротко (до 8 слов)\n- Без лишней формальности и восклицательных знаков"
        }),
    );
    let (state, _dir) = setup_state(mock).await;
    let (ai_tx, mut ai_rx) = create_job_channel();
    let state = state.with_ai_queue(ai_tx);
    let app = build_router(state.clone());

    let (alice, alice_tok, _) = seed_user(&state, "Alice", "female").await;
    let (bob, _, _) = seed_user(&state, "Bob", "male").await;
    let chat_id = seed_direct_chat(&state, alice, bob).await;

    // Entries 1..=9 should NOT trigger reflection
    for idx in 1..=9 {
        let (status, body) = send_authed_json(
            &app,
            Method::POST,
            "/api/v1/twin/feedback",
            &alice_tok,
            Some(json!({
                "chat_id": chat_id,
                "suggested_text": format!("Черновик #{idx}!"),
                "actual_text": format!("ок {idx}"),
                "outcome": "edited"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let resp: TwinFeedbackResponse = serde_json::from_value(body).unwrap();
        assert_eq!(resp.total_feedback_count, idx);
        assert!(!resp.reflection_triggered);
        assert_eq!(resp.outcome, TwinFeedbackOutcome::Edited);
    }

    // 10th entry MUST trigger reflection and enqueue AiJob::ReflectTwinStyle
    let (status, body) = send_authed_json(
        &app,
        Method::POST,
        "/api/v1/twin/feedback",
        &alice_tok,
        Some(json!({
            "chat_id": chat_id,
            "suggested_text": "Буду очень рад помочь!",
            "actual_text": null,
            "outcome": "dismissed"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let resp: TwinFeedbackResponse = serde_json::from_value(body).unwrap();
    assert_eq!(resp.total_feedback_count, 10);
    assert!(resp.reflection_triggered);

    let job = tokio::time::timeout(Duration::from_secs(2), ai_rx.recv())
        .await
        .expect("reflect job timeout")
        .expect("reflect job");
    assert_eq!(job, AiJob::ReflectTwinStyle { user_id: alice });

    // Running reflection persists updated user_personas.style_rules
    run_style_reflection(&state, alice).await;
    let persona = sqlx::query!(
        "SELECT style_rules FROM user_personas WHERE user_id = $1",
        alice
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert!(persona.style_rules.contains("Пиши коротко"));
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn twin_needs_owner_handoff_on_missing_fact() {
    let mock = MockAiProvider::new().with_json_response(
        "кафешка",
        json!({
            "should_reply": false,
            "reply": null,
            "needs_owner": true,
            "handoff_reason": "Название кафе отсутствует в памяти и истории чата"
        }),
    );
    let (state, _dir) = setup_state(mock).await;
    let (owner, _, _) = seed_user(&state, "Timur", "male").await;
    let (peer, _, _) = seed_user(&state, "Aigerim", "female").await;
    let chat_id = seed_direct_chat(&state, owner, peer).await;

    sqlx::query!(
        "UPDATE chat_members SET twin_enabled = TRUE WHERE chat_id = $1 AND user_id = $2",
        chat_id,
        owner
    )
    .execute(&state.db)
    .await
    .unwrap();

    sqlx::query!(
        r#"
        INSERT INTO twin_settings (user_id, enabled, mode, ghost_text_enabled, auto_reply_when_offline)
        VALUES ($1, TRUE, 'suggest', TRUE, TRUE)
        "#,
        owner
    )
    .execute(&state.db)
    .await
    .unwrap();

    let mut rx_owner = state.ws.subscribe(owner).await;

    let msg_id = sqlx::query!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', 'Как называется та кафешка, куда мы ходили?') RETURNING id",
        chat_id,
        peer
    )
    .fetch_one(&state.db)
    .await
    .unwrap()
    .id;

    let dto = messages::fetch_message_dto(&state.db, msg_id)
        .await
        .unwrap()
        .unwrap();

    process_digital_twin(&state, &dto, "Как называется та кафешка, куда мы ходили?").await;

    let ev = tokio::time::timeout(Duration::from_secs(2), rx_owner.recv())
        .await
        .expect("TwinNeedsOwner timeout")
        .expect("TwinNeedsOwner event");
    match ev {
        ServerEvent::TwinNeedsOwner {
            chat_id: ev_chat,
            message_id: ev_msg,
            reason,
        } => {
            assert_eq!(ev_chat, chat_id);
            assert_eq!(ev_msg, msg_id);
            assert!(reason.contains("кафе"));
        }
        other => panic!("expected TwinNeedsOwner, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn on_demand_twin_suggest_endpoint_respects_membership_prefix_and_isolation() {
    let mock = MockAiProvider::new().with_json_response(
        "partial draft prefix",
        json!({
            "should_reply": true,
            "reply": "Буду в офисе во вторник с 11:00",
            "needs_owner": false,
            "handoff_reason": null
        }),
    );
    let (state, _dir) = setup_state(mock).await;
    let app = build_router(state.clone());

    let (owner, owner_tok, _) = seed_user(&state, "Timur", "male").await;
    let (peer, _, _) = seed_user(&state, "Aigerim", "female").await;
    let (_outsider, outsider_tok, _) = seed_user(&state, "Outsider", "male").await;

    let chat_id = seed_direct_chat(&state, owner, peer).await;

    sqlx::query!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', 'Во сколько ты будешь во вторник?')",
        chat_id,
        peer
    )
    .execute(&state.db)
    .await
    .unwrap();

    // Non-member MUST be rejected (404 so chat existence is not leaked)
    let (status_denied, _) = send_authed_json(
        &app,
        Method::POST,
        &format!("/api/v1/chats/{chat_id}/twin/suggest"),
        &outsider_tok,
        Some(json!({ "draft_prefix": "Буду в офисе" })),
    )
    .await;
    assert_eq!(status_denied, StatusCode::NOT_FOUND);

    // Authenticated member receives on-demand suggestion respecting draft_prefix
    let (status_ok, body) = send_authed_json(
        &app,
        Method::POST,
        &format!("/api/v1/chats/{chat_id}/twin/suggest"),
        &owner_tok,
        Some(json!({ "draft_prefix": "Буду в офисе" })),
    )
    .await;
    assert_eq!(status_ok, StatusCode::OK);
    let parsed: SuggestTwinDraftResponse = serde_json::from_value(body).expect("suggest resp");
    assert_eq!(
        parsed.suggestion.as_deref(),
        Some("Буду в офисе во вторник с 11:00")
    );
    assert!(!parsed.needs_owner);
    assert!(parsed.handoff_reason.is_none());
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn stage_c_message_actions_manual_ai_and_catchup_flow() {
    use contexta_common::{ChatCatchupDto, MemoryItemDto, MemoryVisibility, MessageDto};

    let mock = MockAiProvider::new().with_json_response(
        "recent chat messages",
        json!({
            "bullets": [
                "Алиса предложила перенести демо на пятницу.",
                "Боб подтвердил готовность презентации."
            ]
        }),
    );
    let (state, _dir) = setup_state(mock).await;
    let app = build_router(state.clone());

    let (alice, alice_tok, _) = seed_user(&state, "Alice", "female").await;
    let (bob, bob_tok, _) = seed_user(&state, "Bob", "male").await;
    let chat_id = seed_direct_chat(&state, alice, bob).await;

    let mut rx_bob = state.ws.subscribe(bob).await;

    // 1. Send original message and reply to it using `reply_to_message_id`
    let (status_m1, body_m1) = send_authed_json(
        &app,
        Method::POST,
        &format!("/api/v1/chats/{chat_id}/messages"),
        &alice_tok,
        Some(json!({ "text": "Давай перенесём демо на пятницу" })),
    )
    .await;
    assert_eq!(status_m1, StatusCode::CREATED);
    let m1: MessageDto = serde_json::from_value(body_m1).expect("m1");

    let (status_m2, body_m2) = send_authed_json(
        &app,
        Method::POST,
        &format!("/api/v1/chats/{chat_id}/messages"),
        &bob_tok,
        Some(json!({
            "text": "Согласен, презентация готова",
            "reply_to_message_id": m1.id
        })),
    )
    .await;
    assert_eq!(status_m2, StatusCode::CREATED);
    let m2: MessageDto = serde_json::from_value(body_m2).expect("m2");
    assert_eq!(m2.reply_to_id, Some(m1.id));

    // 2. Edit message: non-sender forbidden, sender succeeds and sets edited_at
    let (status_edit_denied, _) = send_authed_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/messages/{}", m1.id),
        &bob_tok,
        Some(json!({ "content": "Взломанный текст" })),
    )
    .await;
    assert_eq!(status_edit_denied, StatusCode::UNAUTHORIZED);

    let (status_edit_ok, body_edit) = send_authed_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/messages/{}", m1.id),
        &alice_tok,
        Some(json!({ "content": "Давай перенесём демо на пятницу в 16:00" })),
    )
    .await;
    assert_eq!(status_edit_ok, StatusCode::OK);
    let edited: MessageDto = serde_json::from_value(body_edit).expect("edited");
    assert_eq!(
        edited.text.as_deref(),
        Some("Давай перенесём демо на пятницу в 16:00")
    );
    assert!(edited.edited_at.is_some());

    // 3. Assign and unlink thread via PATCH /api/v1/messages/{id}/thread
    let thread_id = sqlx::query_scalar!(
        "INSERT INTO threads (chat_id, title, color_idx, message_count) VALUES ($1, 'Демо', 2, 0) RETURNING id",
        chat_id
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    let (status_link, body_link) = send_authed_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/messages/{}/thread", m1.id),
        &bob_tok,
        Some(json!({ "thread_id": thread_id })),
    )
    .await;
    assert_eq!(status_link, StatusCode::OK);
    let linked: MessageDto = serde_json::from_value(body_link).expect("linked");
    assert_eq!(linked.thread_id, Some(thread_id));

    let (status_unlink, body_unlink) = send_authed_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/messages/{}/thread", m1.id),
        &bob_tok,
        Some(json!({ "thread_id": null })),
    )
    .await;
    assert_eq!(status_unlink, StatusCode::OK);
    let unlinked: MessageDto = serde_json::from_value(body_unlink).expect("unlinked");
    assert!(unlinked.thread_id.is_none());

    // 4. Pin manual memory via POST /api/v1/chats/{id}/memories
    let (status_mem, body_mem) = send_authed_json(
        &app,
        Method::POST,
        &format!("/api/v1/chats/{chat_id}/memories"),
        &alice_tok,
        Some(json!({
            "content": "Демо перенесено на пятницу 16:00",
            "kind": "decision",
            "source_message_id": m1.id
        })),
    )
    .await;
    assert_eq!(status_mem, StatusCode::CREATED);
    let mem: MemoryItemDto = serde_json::from_value(body_mem).expect("mem");
    assert_eq!(mem.visibility, MemoryVisibility::ChatOnly);
    assert_eq!(mem.source_message_id, Some(m1.id));

    // 5. On-demand catch-up via POST /api/v1/chats/{id}/catchup
    let (status_catchup, body_catchup) = send_authed_json(
        &app,
        Method::POST,
        &format!("/api/v1/chats/{chat_id}/catchup"),
        &bob_tok,
        None,
    )
    .await;
    assert_eq!(status_catchup, StatusCode::OK);
    let catchup: ChatCatchupDto = serde_json::from_value(body_catchup).expect("catchup");
    assert_eq!(catchup.chat_id, chat_id);
    assert!(catchup.message_count >= 2);
    assert_eq!(catchup.bullets.len(), 2);

    // 6. Delete message: non-sender forbidden, sender succeeds and broadcasts MessageDeleted
    let (status_del_denied, _) = send_authed_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/messages/{}", m1.id),
        &bob_tok,
        None,
    )
    .await;
    assert_eq!(status_del_denied, StatusCode::UNAUTHORIZED);

    let (status_del_ok, _) = send_authed_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/messages/{}", m1.id),
        &alice_tok,
        None,
    )
    .await;
    assert_eq!(status_del_ok, StatusCode::NO_CONTENT);

    // Drain rx_bob and verify MessageDeleted arrived
    let mut saw_deleted = false;
    while let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_millis(200), rx_bob.recv()).await {
        if let ServerEvent::MessageDeleted {
            chat_id: c,
            message_id: m,
        } = ev
        {
            if c == chat_id && m == m1.id {
                saw_deleted = true;
                break;
            }
        }
    }
    assert!(saw_deleted, "expected ServerEvent::MessageDeleted on WS");
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn twin_burst_of_four_messages_sends_at_most_one_auto_reply() {
    use contexta_server::ai::twin::process_digital_twin;
    use contexta_server::messages::fetch_message_dto;

    let mock = MockAiProvider::new().with_json_response(
        "layer 3",
        json!({
            "should_reply": true,
            "reply": "Да, скоро подойду!",
            "needs_owner": false,
            "handoff_reason": null
        }),
    );
    let (state, _dir) = setup_state(mock).await;

    let (owner, _, _) = seed_user(&state, "Owner", "male").await;
    let (peer, _, _) = seed_user(&state, "Peer", "female").await;
    let chat_id = seed_direct_chat(&state, owner, peer).await;

    sqlx::query!(
        r#"
        INSERT INTO twin_settings (user_id, enabled, mode, ghost_text_enabled, auto_reply_when_offline)
        VALUES ($1, TRUE, 'auto_reply', TRUE, TRUE)
        ON CONFLICT (user_id) DO UPDATE
        SET enabled = TRUE, mode = 'auto_reply', auto_reply_when_offline = TRUE
        "#,
        owner
    )
    .execute(&state.db)
    .await
    .unwrap();

    sqlx::query!(
        "UPDATE chat_members SET twin_enabled = TRUE WHERE chat_id = $1 AND user_id = $2",
        chat_id,
        owner
    )
    .execute(&state.db)
    .await
    .unwrap();

    // Insert 4 rapid burst messages from peer and fire 4 concurrent Twin tasks
    let mut handles = Vec::new();
    for text in [
        "Ты где?",
        "Мы уже ждём",
        "Скоро будешь?",
        "Напиши как выйдешь",
    ] {
        let msg_id = sqlx::query_scalar!(
            "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', $3) RETURNING id",
            chat_id,
            peer,
            text
        )
        .fetch_one(&state.db)
        .await
        .unwrap();

        let dto = fetch_message_dto(&state.db, msg_id)
            .await
            .unwrap()
            .expect("dto");
        let st = state.clone();
        let body = text.to_owned();
        handles.push(tokio::spawn(async move {
            process_digital_twin(&st, &dto, &body).await;
        }));
    }

    for h in handles {
        h.await.unwrap();
    }

    let twin_reply_count = sqlx::query_scalar!(
        "SELECT COUNT(*) AS \"count!\" FROM messages WHERE chat_id = $1 AND sender_id = $2 AND sent_by_twin = TRUE",
        chat_id,
        owner
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    assert_eq!(
        twin_reply_count, 1,
        "burst of 4 rapid messages must produce at most 1 Digital Twin reply"
    );
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn stage_d_multi_bubble_twin_selective_reply_to_and_partial_handoff() {
    use std::sync::Mutex as StdMutex;

    use async_trait::async_trait;
    use contexta_server::ai::traits::{AiError, LlmProvider};
    use contexta_server::messages::fetch_message_dto;

    struct InspectingTwinLlm {
        captured_user_prompt: Arc<StdMutex<Option<String>>>,
    }

    #[async_trait]
    impl LlmProvider for InspectingTwinLlm {
        async fn complete_json(&self, _system: &str, user: &str) -> Result<Value, AiError> {
            *self.captured_user_prompt.lock().unwrap() = Some(user.to_owned());
            Ok(json!({
                "replies": [
                    { "reply_to": "m2", "text": "следующая прививка на 3-й день" },
                    { "reply_to": null, "text": "потом ещё на 7-й день" }
                ],
                "needs_owner": true,
                "handoff_reason": "Собеседник спросил, как именно укусила собака — этого нет в истории"
            }))
        }

        async fn complete_text(&self, _system: &str, _user: &str) -> Result<String, AiError> {
            Ok("ok".to_owned())
        }
    }

    let captured_prompt = Arc::new(StdMutex::new(None::<String>));
    let (mut state, _dir) = setup_state(MockAiProvider::new()).await;
    let mock = Arc::new(MockAiProvider::new());
    let ai_cfg = AiConfig {
        enabled: true,
        api_key: Some("mock-key".to_owned()),
        twin_debounce_ms: 15,
        twin_offline_delay_secs: 0,
        twin_burst_delay_ms: 10,
        ..AiConfig::default()
    };
    state = state.with_ai(AiServices::new(
        mock.clone(),
        Arc::new(InspectingTwinLlm {
            captured_user_prompt: Arc::clone(&captured_prompt),
        }),
        mock,
        ai_cfg,
    ));

    let (owner, _, _) = seed_user(&state, "Amir", "male").await;
    let (peer, _, _) = seed_user(&state, "Ангелина", "female").await;
    let chat_id = seed_direct_chat(&state, owner, peer).await;

    sqlx::query!(
        r#"
        INSERT INTO twin_settings (user_id, enabled, mode, ghost_text_enabled, auto_reply_when_offline)
        VALUES ($1, TRUE, 'auto_reply', TRUE, TRUE)
        ON CONFLICT (user_id) DO UPDATE
        SET enabled = TRUE, mode = 'auto_reply', auto_reply_when_offline = TRUE
        "#,
        owner
    )
    .execute(&state.db)
    .await
    .unwrap();
    sqlx::query!(
        "UPDATE chat_members SET twin_enabled = TRUE WHERE chat_id = $1 AND user_id = $2",
        chat_id,
        owner
    )
    .execute(&state.db)
    .await
    .unwrap();

    // Seed earlier owner message (m1) and two new peer messages (m2 replying to m1, m3 unstated story).
    let m1_id = sqlx::query_scalar!(
        "INSERT INTO messages (chat_id, sender_id, kind, text, created_at) VALUES ($1, $2, 'text', $3, NOW() - INTERVAL '5 minutes') RETURNING id",
        chat_id,
        owner,
        "меня вчера собака укусила, прививки на 0, 3 и 7 день"
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    let m2_id = sqlx::query_scalar!(
        "INSERT INTO messages (chat_id, sender_id, reply_to_id, kind, text, created_at) VALUES ($1, $2, $3, 'text', $4, NOW() - INTERVAL '2 seconds') RETURNING id",
        chat_id,
        peer,
        m1_id,
        "Ого! Когда следующая прививка?"
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    let m3_id = sqlx::query_scalar!(
        "INSERT INTO messages (chat_id, sender_id, kind, text, created_at) VALUES ($1, $2, 'text', $3, NOW() - INTERVAL '1 second') RETURNING id",
        chat_id,
        peer,
        "А как вообще это случилось?"
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    // Capture owner-targeted WS events (TwinNeedsOwner) while keeping owner marked offline for AutoReply.
    // Note: peer subscribes to WS to observe TypingChanged + MessageReceived.
    let (mut peer_rx, _) = state.ws.connect(peer).await;

    let incoming_dto = fetch_message_dto(&state.db, m3_id)
        .await
        .unwrap()
        .expect("m3 dto");
    process_digital_twin(&state, &incoming_dto, "А как вообще это случилось?").await;

    // 1. Verify prompt formatting: role labels, reply_to snippet, Style DNA, and separated NEW incoming section.
    let prompt_text = captured_prompt
        .lock()
        .unwrap()
        .clone()
        .expect("LLM must have been invoked");
    assert!(
        prompt_text.contains("[m1] ТЫ (Amir):"),
        "expected owner role label in prompt: {prompt_text}"
    );
    assert!(
        prompt_text.contains("[m2] СОБЕСЕДНИК (Ангелина, ответ на m1"),
        "expected peer reply-to annotation in prompt: {prompt_text}"
    );
    assert!(prompt_text.contains("Behavioral Style DNA"));
    assert!(prompt_text.contains("НОВЫЕ входящие сообщения собеседника"));

    // 2. Verify 2 sequential twin messages persisted with selective reply_to_id on bubble #1.
    let twin_rows = sqlx::query!(
        r#"
        SELECT reply_to_id, text
        FROM messages
        WHERE chat_id = $1 AND sender_id = $2 AND sent_by_twin = TRUE
        ORDER BY created_at ASC, id ASC
        "#,
        chat_id,
        owner
    )
    .fetch_all(&state.db)
    .await
    .unwrap();

    assert_eq!(twin_rows.len(), 2, "expected 2 sequential twin bubbles");
    assert_eq!(
        twin_rows[0].reply_to_id,
        Some(m2_id),
        "first bubble must selectively target m2"
    );
    assert_eq!(
        twin_rows[0].text.as_deref(),
        Some("следующая прививка на 3-й день")
    );
    assert_eq!(twin_rows[1].reply_to_id, None);
    assert_eq!(twin_rows[1].text.as_deref(), Some("потом ещё на 7-й день"));

    // 3. Verify peer received both MessageReceived events and TypingChanged frames over WS.
    let mut received_twin_msgs = 0usize;
    let mut saw_typing = false;
    while let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_millis(100), peer_rx.recv()).await {
        match ev {
            ServerEvent::MessageReceived { message } if message.sent_by_twin => {
                received_twin_msgs += 1;
            }
            ServerEvent::TypingChanged {
                is_typing: true, ..
            } => {
                saw_typing = true;
            }
            _ => {}
        }
    }
    assert_eq!(received_twin_msgs, 2);
    assert!(saw_typing);

    // 4. Connect owner (online -> GhostText route) and verify simultaneous TwinDraftSuggested + TwinNeedsOwner!
    let (mut owner_rx, _) = state.ws.connect(owner).await;
    let m4_id = sqlx::query_scalar!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', $3) RETURNING id",
        chat_id,
        peer,
        "И ещё расскажи подробнее, что было?"
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    let m4_dto = fetch_message_dto(&state.db, m4_id)
        .await
        .unwrap()
        .expect("m4 dto");
    process_digital_twin(&state, &m4_dto, "И ещё расскажи подробнее, что было?").await;

    let mut saw_draft = false;
    let mut saw_needs_owner = false;
    while let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_millis(150), owner_rx.recv()).await {
        match ev {
            ServerEvent::TwinDraftSuggested {
                chat_id: c,
                suggested_text,
            } if c == chat_id && suggested_text.contains("прививка на 3-й день") => {
                saw_draft = true;
            }
            ServerEvent::TwinNeedsOwner {
                chat_id: c,
                message_id: m,
                reason,
            } if c == chat_id && m == m4_id && reason.contains("собака") => {
                saw_needs_owner = true;
            }
            _ => {}
        }
    }
    assert!(
        saw_draft,
        "online partial answer must deliver TwinDraftSuggested"
    );
    assert!(
        saw_needs_owner,
        "partial answer with needs_owner=true must ALSO deliver TwinNeedsOwner"
    );
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn stage_d_session_digest_succeeds_when_embeddings_degraded() {
    use async_trait::async_trait;
    use contexta_server::ai::traits::{AiError, EmbeddingProvider};

    struct DegradedEmbeddingProvider;

    #[async_trait]
    impl EmbeddingProvider for DegradedEmbeddingProvider {
        async fn embed(&self, _text: &str) -> Result<Vec<f32>, AiError> {
            Err(AiError::Upstream(
                "HTTP 400: Provider returned error: DEGRADED".to_owned(),
            ))
        }
    }

    let (mut state, _dir) = setup_state(MockAiProvider::new()).await;
    let (alice, _, _) = seed_user(&state, "Alice", "female").await;
    let (bob, _, _) = seed_user(&state, "Bob", "male").await;
    let chat_id = seed_direct_chat(&state, alice, bob).await;

    // Seed an existing thread (even with NULL centroid) so the fallback recent-thread query returns it.
    let existing_thread_id = sqlx::query_scalar!(
        r#"
        INSERT INTO threads (chat_id, title, summary, centroid, color_idx, message_count, last_message_at)
        VALUES ($1, 'Подготовка релиза', 'Обсуждение сроков релиза', NULL, 2, 1, NOW() - INTERVAL '1 hour')
        RETURNING id
        "#,
        chat_id
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    let msg_id = sqlx::query_scalar!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', $3) RETURNING id",
        chat_id,
        alice,
        "Договорились выкатить релиз в пятницу в 18:00"
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    let llm_mock = Arc::new(MockAiProvider::new().with_json_response(
        "unified session digest",
        json!({
            "thread_assignments": [
                {
                    "message_id": msg_id,
                    "thread_id": existing_thread_id
                }
            ],
            "memories": [
                {
                    "kind": "deadline",
                    "content": "Выкатить релиз в пятницу в 18:00",
                    "visibility": "chat_only",
                    "source_message_id": msg_id
                }
            ],
            "relationship_updates": []
        }),
    ));
    state = state.with_ai(AiServices::new(
        Arc::new(DegradedEmbeddingProvider),
        llm_mock.clone(),
        llm_mock,
        AiConfig {
            enabled: true,
            api_key: Some("mock-key".to_owned()),
            ..AiConfig::default()
        },
    ));

    // Must NOT abort when embeddings return DEGRADED!
    digest_chat_session(&state, chat_id, vec![msg_id]).await;

    let assigned_thread =
        sqlx::query_scalar!("SELECT thread_id FROM messages WHERE id = $1", msg_id)
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!(
        assigned_thread,
        Some(existing_thread_id),
        "message must be assigned to recent thread even when embeddings are DEGRADED"
    );

    let mem_count = sqlx::query_scalar!(
        "SELECT COUNT(*) AS \"count!\" FROM chat_memories WHERE chat_id = $1 AND source_message_id = $2",
        chat_id,
        msg_id
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(
        mem_count, 1,
        "memory extraction must succeed even when embeddings are DEGRADED"
    );
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn stage_d_chat_info_separates_voice_messages_from_files() {
    use contexta_common::ChatInfoDto;

    let (state, _dir) = setup_state(MockAiProvider::new()).await;
    let app = build_router(state.clone());

    let (alice, alice_tok, _) = seed_user(&state, "Alice", "female").await;
    let (bob, _, _) = seed_user(&state, "Bob", "male").await;
    let chat_id = seed_direct_chat(&state, alice, bob).await;

    // Upload 1 voice message (kind=voice) and 1 PDF file (kind=file).
    let boundary = "----contexta-stage-d-boundary";
    let voice_body = format!(
        "--{boundary}\r\n\
         Content-Disposition: form-data; name=\"kind\"\r\n\r\n\
         voice\r\n\
         --{boundary}\r\n\
         Content-Disposition: form-data; name=\"duration_ms\"\r\n\r\n\
         4200\r\n\
         --{boundary}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"934688a4-raw-voice.wav\"\r\n\
         Content-Type: audio/wav\r\n\r\n\
         RIFF0000WAVEfmt data1234567890\r\n\
         --{boundary}--\r\n"
    );
    let voice_req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1/chats/{chat_id}/attachments"))
        .header(AUTHORIZATION, format!("Bearer {alice_tok}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(voice_body))
        .unwrap();
    let voice_resp = app.clone().oneshot(voice_req).await.unwrap();
    assert_eq!(voice_resp.status(), StatusCode::CREATED);

    let file_body = format!(
        "--{boundary}\r\n\
         Content-Disposition: form-data; name=\"kind\"\r\n\r\n\
         file\r\n\
         --{boundary}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"quarterly_report.pdf\"\r\n\
         Content-Type: application/pdf\r\n\r\n\
         %PDF-1.4 mock report bytes\r\n\
         --{boundary}--\r\n"
    );
    let file_req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1/chats/{chat_id}/attachments"))
        .header(AUTHORIZATION, format!("Bearer {alice_tok}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(file_body))
        .unwrap();
    let file_resp = app.clone().oneshot(file_req).await.unwrap();
    assert_eq!(file_resp.status(), StatusCode::CREATED);

    // Fetch GET /api/v1/chats/{id}/info and verify strict separation.
    let (status, info_json) = send_authed_json(
        &app,
        Method::GET,
        &format!("/api/v1/chats/{chat_id}/info"),
        &alice_tok,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let info: ChatInfoDto = serde_json::from_value(info_json).expect("ChatInfoDto");

    assert_eq!(
        info.voices.len(),
        1,
        "expected 1 voice entry in info.voices"
    );
    assert_eq!(info.voices[0].mime_type, "audio/wav");
    assert_eq!(info.voices[0].duration_ms, Some(4200));
    assert_eq!(info.voices[0].sender_name, "Alice");

    assert_eq!(
        info.files.len(),
        1,
        "expected only generic PDF in info.files"
    );
    assert_eq!(
        info.files[0].file_name.as_deref(),
        Some("quarterly_report.pdf")
    );
    assert!(
        !info
            .files
            .iter()
            .any(|f| f.file_name.as_deref().unwrap_or_default().ends_with(".wav")),
        "voice .wav attachments must NEVER appear in info.files"
    );
}
