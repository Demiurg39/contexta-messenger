use contexta_common::ContextaError;

use crate::runtime::ClientRuntime;

/// Initializes the Contexta Rust client core with server base URL, local SQLite cache path,
/// and an optional persisted JWT auth token.
pub async fn init_client(
    server_url: String,
    db_path: String,
    auth_token: Option<String>,
) -> Result<(), ContextaError> {
    let _ = ClientRuntime::global()
        .init(&server_url, &db_path, auth_token)
        .await?;
    Ok(())
}

/// Updates or clears the current JWT access token in the client runtime.
///
/// When clearing the token (`None` / logout) or switching to a different token, actively cancels
/// the WebSocket connection and wipes all user-scoped tables in the local SQLite cache so no
/// previous account's data can leak across sessions.
pub async fn set_auth_token(token: Option<String>) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    let prev = ctx.auth_token().await;
    let next = token.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());

    if next.is_none() {
        ctx.cancel_ws().await;
        ctx.set_auth_token(None).await;
        ctx.db.clear_all().await?;
    } else if prev != next {
        if prev.is_some() {
            ctx.cancel_ws().await;
            ctx.db.clear_all().await?;
        }
        ctx.set_auth_token(next).await;
    }
    Ok(())
}

/// Logs out the current session: disconnects WebSocket, clears JWT token, and wipes all
/// user-scoped tables in local SQLite.
pub async fn logout() -> Result<(), ContextaError> {
    set_auth_token(None).await
}

/// Clears all locally cached SQLite records (chats, messages, threads, memories, profile, sync state).
pub async fn clear_local_cache() -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ctx.db.clear_all().await
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use axum::routing::{get, patch, post};
    use axum::{Json, Router};
    use chrono::Utc;
    use contexta_common::{
        ChatKind, ChatSummary, DeliveryStatus, MemoryItemDto, MemoryKind, MessageDto, MessageKind,
        UserProfile,
    };
    use serde_json::json;
    use tokio::net::TcpListener;
    use uuid::Uuid;

    use super::*;
    use crate::api::{auth, chats, messages, search};

    #[tokio::test]
    async fn client_lifecycle_rest_and_sqlite_write_through_offline_fallback() {
        let user_id = Uuid::new_v4();
        let chat_id = Uuid::new_v4();
        let memory_id = Uuid::new_v4();
        let confirmed_msg_id = Uuid::new_v4();

        let sample_profile = UserProfile {
            id: user_id,
            phone: "+15550101234".to_owned(),
            first_name: Some("Alice".to_owned()),
            last_name: Some("Mercer".to_owned()),
            display_name: Some("Alice Mercer".to_owned()),
            username: Some("alice".to_owned()),
            bio: None,
            birthday: None,
            avatar_url: None,
            gender: contexta_common::UserGender::Female,
            is_profile_complete: true,
            is_online: true,
            last_seen_at: Some(Utc::now()),
        };

        let sample_chat = ChatSummary {
            id: chat_id,
            kind: ChatKind::Direct,
            title: "Bob".to_owned(),
            avatar_url: None,
            last_message_preview: Some("Hello".to_owned()),
            last_message_at: Some(Utc::now()),
            unread_count: 0,
            twin_enabled: false,
            is_muted: false,
            is_archived: false,
            is_online: false,
            last_seen_at: None,
            needs_owner_reason: None,
            needs_owner_message_id: None,
            is_blocked: false,
        };

        let profile_for_verify = sample_profile.clone();
        let chat_for_list = sample_chat.clone();

        let app = Router::new()
            .route(
                "/api/v1/auth/verify-otp",
                post(move || {
                    let p = profile_for_verify.clone();
                    async move {
                        Json(json!({
                            "token": "mock-jwt-token",
                            "is_new_user": false,
                            "profile": p,
                        }))
                    }
                }),
            )
            .route(
                "/api/v1/chats",
                get(move || {
                    let c = chat_for_list.clone();
                    async move { Json(vec![c]) }
                }),
            )
            .route(
                "/api/v1/chats/{id}/messages",
                post(move || async move {
                    let msg = MessageDto {
                        id: confirmed_msg_id,
                        chat_id,
                        sender_id: user_id,
                        thread_id: None,
                        reply_to_id: None,
                        kind: MessageKind::Text,
                        text: Some("Optimistic test".to_owned()),
                        transcript: None,
                        sent_by_twin: false,
                        delivery_status: DeliveryStatus::Sent,
                        attachment: None,
                        created_at: Utc::now(),
                        edited_at: None,
                    };
                    (StatusCode::CREATED, Json(msg))
                }),
            )
            .route(
                "/api/v1/memories/{id}",
                patch(move || async move {
                    Json(MemoryItemDto {
                        id: memory_id,
                        chat_id,
                        source_message_id: Some(confirmed_msg_id),
                        kind: MemoryKind::Task,
                        content: "Verify SQLite sync".to_owned(),
                        visibility: contexta_common::MemoryVisibility::ChatOnly,
                        is_done: true,
                        due_at: None,
                        created_at: Utc::now(),
                    })
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        init_client(format!("http://{addr}"), ":memory:".to_owned(), None)
            .await
            .expect("init client");

        // 1. Verify OTP stores token & profile in SQLite
        let auth_res = auth::verify_otp("+15550101234".to_owned(), "123456".to_owned())
            .await
            .expect("verify otp");
        assert_eq!(auth_res.access_token, "mock-jwt-token");
        let ctx = ClientRuntime::global().context().await.unwrap();
        assert_eq!(ctx.auth_token().await.as_deref(), Some("mock-jwt-token"));
        assert_eq!(ctx.db.load_profile().await.unwrap().unwrap().id, user_id);

        // 2. get_chats writes through to SQLite
        let list = chats::get_chats().await.expect("get chats");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, chat_id);

        // 3. send_message creates optimistic Sending row then replaces with confirmed server row
        let sent = messages::send_message(chat_id, "Optimistic test".to_owned(), None, None)
            .await
            .expect("send message");
        assert_eq!(sent.id, confirmed_msg_id);
        let cached_msgs = ctx.db.list_messages(chat_id, None, None, 10).await.unwrap();
        assert_eq!(cached_msgs.len(), 1);
        assert_eq!(cached_msgs[0].id, confirmed_msg_id);
        assert_eq!(cached_msgs[0].delivery_status, DeliveryStatus::Sent);

        // 4. toggle_memory_done writes through to SQLite
        let mem = search::toggle_memory_done(memory_id, true)
            .await
            .expect("toggle memory");
        assert!(mem.is_done);
        let cached_mems = ctx.db.list_memories(chat_id).await.unwrap();
        assert_eq!(cached_mems.len(), 1);
        assert!(cached_mems[0].is_done);

        // 5. Stop mock server -> get_chats falls back to SQLite cache cleanly
        server.abort();
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        let offline_chats = chats::get_chats().await.expect("offline cached chats");
        assert_eq!(offline_chats.len(), 1);
        assert_eq!(offline_chats[0].id, chat_id);

        // 6. Logout / set_auth_token(None) automatically wipes SQLite cache so no account data leaks
        set_auth_token(None).await.expect("clear token");
        assert_eq!(ctx.auth_token().await, None);
        assert!(
            ctx.db.list_chats().await.unwrap().is_empty(),
            "set_auth_token(None) must clear local_chats"
        );
        assert!(
            ctx.db.load_profile().await.unwrap().is_none(),
            "set_auth_token(None) must clear local_profile"
        );
        clear_local_cache().await.expect("clear cache idempotent");
    }
}
