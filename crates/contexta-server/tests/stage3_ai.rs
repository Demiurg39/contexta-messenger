//! Live PostgreSQL integration tests for Stage 3 AI features using deterministic `MockAiProvider`.
//!
//! Marked `#[ignore = "requires live postgres"]` so `nix flake check` passes offline.
//! Execute locally with: `nix develop -c cargo nextest run --workspace --run-ignored all`

use std::sync::Arc;

use axum::body::Body;
use axum::http::header::AUTHORIZATION;
use axum::http::{Request, StatusCode};
use contexta_common::{SearchQueryMode, SearchResponseDto, ServerEvent};
use contexta_server::ai::providers::MockAiProvider;
use contexta_server::ai::worker::{process_job, AiJob};
use contexta_server::ai::AiServices;
use contexta_server::auth::issue_jwt;
use contexta_server::build_router;
use contexta_server::config::{AiConfig, JwtConfig};
use contexta_server::sms::ConsoleSmsProvider;
use contexta_server::state::AppState;
use contexta_server::storage::LocalDiskStorage;
use contexta_server::ws::WsHub;
use http_body_util::BodyExt;
use rand::Rng;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

async fn setup_ai_state(mock: MockAiProvider) -> (AppState, TempDir) {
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
        JwtConfig::new("stage3-test-jwt-secret-0123456789", 3600).expect("jwt"),
    )
    .with_ai(ai);

    (state, dir)
}

async fn seed_user_and_chat(state: &AppState) -> (Uuid, Uuid, Uuid) {
    let mut rng = rand::rng();
    let p1 = format!("+1{}", rng.random_range(1_000_000_000u64..9_999_999_999));
    let p2 = format!("+1{}", rng.random_range(1_000_000_000u64..9_999_999_999));

    let u1 = sqlx::query!("INSERT INTO users (phone, first_name, display_name) VALUES ($1, 'Alice', 'Alice') RETURNING id", p1)
        .fetch_one(&state.db)
        .await
        .unwrap()
        .id;
    let u2 = sqlx::query!("INSERT INTO users (phone, first_name, display_name) VALUES ($1, 'Bob', 'Bob') RETURNING id", p2)
        .fetch_one(&state.db)
        .await
        .unwrap()
        .id;
    let chat_id = sqlx::query!("INSERT INTO chats (kind, title, created_by) VALUES ('direct', 'Test Chat', $1) RETURNING id", u1)
        .fetch_one(&state.db)
        .await
        .unwrap()
        .id;
    sqlx::query!(
        "INSERT INTO chat_members (chat_id, user_id) VALUES ($1, $2), ($1, $3)",
        chat_id,
        u1,
        u2
    )
    .execute(&state.db)
    .await
    .unwrap();

    (u1, u2, chat_id)
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn voice_transcription_and_auto_threading_group_related_and_split_unrelated() {
    let mock = MockAiProvider::new()
        .with_topic_axis("budget", 0)
        .with_topic_axis("vacation", 1)
        .with_text_response("budget", "Budget Planning")
        .with_text_response("vacation", "Summer Vacation")
        .with_transcript("Let us review the Q4 budget numbers");

    let (state, _dir) = setup_ai_state(mock).await;
    let (u1, u2, chat_id) = seed_user_and_chat(&state).await;
    let mut rx_u2 = state.ws.subscribe(u2).await;

    // 1. Voice message about "budget" -> transcribed + spawns thread #1 (color_idx = 0)
    let voice_msg_id = sqlx::query!(
        r#"
        INSERT INTO messages (chat_id, sender_id, kind, attachment_url, attachment_mime, attachment_name, attachment_size)
        VALUES ($1, $2, 'voice', '/api/v1/attachments/test', 'audio/ogg', 'clip.ogg', 9)
        RETURNING id
        "#,
        chat_id,
        u1
    )
    .fetch_one(&state.db)
    .await
    .unwrap()
    .id;

    let key = format!("attachments/{chat_id}/{voice_msg_id}");
    state.storage.put(&key, b"ogg-bytes").await.unwrap();
    sqlx::query!(
        r#"
        INSERT INTO attachments (chat_id, uploader_id, message_id, storage_key, file_name, mime_type, size_bytes)
        VALUES ($1, $2, $3, $4, 'clip.ogg', 'audio/ogg', 9)
        "#,
        chat_id,
        u1,
        voice_msg_id,
        key
    )
    .execute(&state.db)
    .await
    .unwrap();

    process_job(
        &state,
        AiJob::ProcessMessage {
            message_id: voice_msg_id,
            chat_id,
            sender_id: u1,
        },
    )
    .await;

    let m1 = sqlx::query!(
        "SELECT transcript, thread_id FROM messages WHERE id = $1",
        voice_msg_id
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(
        m1.transcript.as_deref(),
        Some("Let us review the Q4 budget numbers")
    );
    let thread_1 = m1.thread_id.expect("voice message assigned to thread 1");

    // 2. Second message also about "budget" -> joins thread #1
    let msg2_id = sqlx::query!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', 'Please approve the budget spreadsheet') RETURNING id",
        chat_id,
        u2
    )
    .fetch_one(&state.db)
    .await
    .unwrap()
    .id;

    process_job(
        &state,
        AiJob::ProcessMessage {
            message_id: msg2_id,
            chat_id,
            sender_id: u2,
        },
    )
    .await;

    let m2_thread = sqlx::query!("SELECT thread_id FROM messages WHERE id = $1", msg2_id)
        .fetch_one(&state.db)
        .await
        .unwrap()
        .thread_id;
    assert_eq!(m2_thread, Some(thread_1));

    // 3. Unrelated message about "vacation" -> spawns thread #2 with color_idx = 1
    let msg3_id = sqlx::query!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', 'Where should we go for vacation?') RETURNING id",
        chat_id,
        u1
    )
    .fetch_one(&state.db)
    .await
    .unwrap()
    .id;

    process_job(
        &state,
        AiJob::ProcessMessage {
            message_id: msg3_id,
            chat_id,
            sender_id: u1,
        },
    )
    .await;

    let m3_thread = sqlx::query!("SELECT thread_id FROM messages WHERE id = $1", msg3_id)
        .fetch_one(&state.db)
        .await
        .unwrap()
        .thread_id
        .expect("unrelated message assigned to new thread");
    assert_ne!(m3_thread, thread_1);

    let t1 = sqlx::query!(
        "SELECT title, color_idx, message_count FROM threads WHERE id = $1",
        thread_1
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(t1.title, "Budget Planning");
    assert_eq!(t1.color_idx, 0);
    assert_eq!(t1.message_count, 2);

    let t2 = sqlx::query!(
        "SELECT title, color_idx, message_count FROM threads WHERE id = $1",
        m3_thread
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(t2.title, "Summer Vacation");
    assert_eq!(t2.color_idx, 1);
    assert_eq!(t2.message_count, 1);

    // Verify WebSocket received ThreadUpdated & MessageUpdated events
    let mut saw_thread_updated = false;
    let mut saw_msg_updated = false;
    while let Ok(ev) = rx_u2.try_recv() {
        match ev {
            ServerEvent::ThreadUpdated { .. } => saw_thread_updated = true,
            ServerEvent::MessageUpdated { .. } => saw_msg_updated = true,
            _ => {}
        }
    }
    assert!(saw_thread_updated);
    assert!(saw_msg_updated);
}

#[tokio::test]
#[ignore = "requires live postgres"]
async fn live_chat_memory_extraction_deduplicates_and_hybrid_rag_search_synthesizes_answer() {
    let mock = MockAiProvider::new()
        .with_topic_axis("launch", 4)
        .with_topic_axis("coffee", 5)
        .with_json_response(
            "extract structured chat memories",
            json!({
                "memories": [
                    {
                        "kind": "task",
                        "content": "Ship Stage 3 AI engine",
                        "deadline": "2026-12-20"
                    }
                ]
            }),
        )
        .with_text_response(
            "answer the user's question",
            "The team agreed to ship the Stage 3 launch by 2026-12-20.",
        );

    let (state, _dir) = setup_ai_state(mock).await;
    let (u1, u2, chat_id) = seed_user_and_chat(&state).await;
    let mut rx_u2 = state.ws.subscribe(u2).await;

    // 1. Send message with commitment cue -> triggers embedding + memory extraction
    let msg_id = sqlx::query!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', 'Договорились: launch Stage 3, дедлайн 2026-12-20') RETURNING id",
        chat_id,
        u1
    )
    .fetch_one(&state.db)
    .await
    .unwrap()
    .id;

    process_job(
        &state,
        AiJob::ProcessMessage {
            message_id: msg_id,
            chat_id,
            sender_id: u1,
        },
    )
    .await;

    // Re-running extraction for a second cue message must deduplicate existing memory
    let msg2_id = sqlx::query!(
        "INSERT INTO messages (chat_id, sender_id, kind, text) VALUES ($1, $2, 'text', 'Reminder: launch deadline 2026-12-20') RETURNING id",
        chat_id,
        u2
    )
    .fetch_one(&state.db)
    .await
    .unwrap()
    .id;

    process_job(
        &state,
        AiJob::ProcessMessage {
            message_id: msg2_id,
            chat_id,
            sender_id: u2,
        },
    )
    .await;

    let mem_rows = sqlx::query!(
        "SELECT kind, content FROM chat_memories WHERE chat_id = $1",
        chat_id
    )
    .fetch_all(&state.db)
    .await
    .unwrap();
    assert_eq!(mem_rows.len(), 1);
    assert_eq!(mem_rows[0].kind, "task");
    assert_eq!(mem_rows[0].content, "Ship Stage 3 AI engine");

    let mut saw_memory_event = false;
    while let Ok(ev) = rx_u2.try_recv() {
        if matches!(ev, ServerEvent::MemoryExtracted { .. }) {
            saw_memory_event = true;
        }
    }
    assert!(saw_memory_event);

    // 2. Semantic RAG search via GET /api/v1/search
    let token = issue_jwt(u1, &state.jwt).expect("jwt");
    let app = build_router(state.clone());

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/v1/search?q=when+is+the+launch&chat_id={chat_id}"
                ))
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("semantic search response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let rag: SearchResponseDto = serde_json::from_slice(&body).expect("parse RAG response");
    assert_eq!(rag.mode, SearchQueryMode::Semantic);
    assert_eq!(
        rag.ai_answer.as_deref(),
        Some("The team agreed to ship the Stage 3 launch by 2026-12-20.")
    );
    assert!(!rag.citations.is_empty());
    assert!(!rag.results.is_empty());

    // 3. Quoted exact search continues using ILIKE / pg_trgm with ai_answer = None
    let exact_resp = app
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/v1/search?q=%222026-12-20%22&chat_id={chat_id}"
                ))
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("exact search response");
    assert_eq!(exact_resp.status(), StatusCode::OK);
    let exact_body = exact_resp.into_body().collect().await.unwrap().to_bytes();
    let exact: SearchResponseDto = serde_json::from_slice(&exact_body).expect("parse exact");
    assert_eq!(exact.mode, SearchQueryMode::Exact);
    assert!(exact.ai_answer.is_none());
    assert!(exact.citations.is_empty());
    assert_eq!(exact.results.len(), 2);
}
