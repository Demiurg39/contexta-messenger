use contexta_common::{
    ChatCatchupDto, ChatInfoDto, ChatKind, ChatSummary, ContactDto, ContextaError, ThreadDto,
};
use uuid::Uuid;

use crate::http::ApiClient;
use crate::runtime::ClientRuntime;

/// Returns the current user's chat list (write-through SQLite cache with offline fallback).
pub async fn get_chats() -> Result<Vec<ChatSummary>, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    match ApiClient::new(ctx.clone()).get_chats().await {
        Ok(chats) => {
            ctx.db.upsert_chats(chats.clone()).await?;
            Ok(chats)
        }
        Err(ContextaError::Network(err)) => {
            let cached = ctx.db.list_chats().await?;
            if cached.is_empty() {
                Err(ContextaError::Network(err))
            } else {
                Ok(cached)
            }
        }
        Err(err) => Err(err),
    }
}

/// Creates a direct or group chat on the server and caches it locally.
pub async fn create_chat(
    kind: ChatKind,
    member_ids: Vec<Uuid>,
    title: Option<String>,
    description: Option<String>,
) -> Result<ChatSummary, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    let chat = ApiClient::new(ctx.clone())
        .create_chat(kind, member_ids, title, description)
        .await?;
    ctx.db.upsert_chat(chat.clone()).await?;
    Ok(chat)
}

/// Returns detailed chat profile info and dynamic tab lists for a given chat, refreshing local cache.
pub async fn get_chat_info(chat_id: Uuid) -> Result<ChatInfoDto, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    let info = ApiClient::new(ctx.clone()).get_chat_info(chat_id).await?;
    ctx.db.upsert_chat(info.chat.clone()).await?;
    ctx.db.upsert_memories(info.memories.clone()).await?;
    Ok(info)
}

/// Enables or disables the digital twin for the specified list of chat IDs and updates local cache.
pub async fn set_twin_for_chats(chat_ids: Vec<Uuid>, enabled: bool) -> Result<(), ContextaError> {
    if chat_ids.is_empty() {
        return Err(ContextaError::Validation(
            "chat_ids must contain at least one chat ID".to_owned(),
        ));
    }
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx.clone())
        .set_twin_for_chats(chat_ids.clone(), enabled)
        .await?;
    ctx.db.set_twin_for_chats(chat_ids, enabled).await?;
    Ok(())
}

/// Clears message history for `chat_id` on the server and wipes locally cached messages for it.
pub async fn clear_chat_history(chat_id: Uuid) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx.clone())
        .clear_chat_history(chat_id)
        .await?;
    ctx.db.clear_chat_messages(chat_id).await?;
    Ok(())
}

/// Deletes/leaves a chat on the server and removes it from the local SQLite cache.
pub async fn delete_chat(chat_id: Uuid) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx.clone()).delete_chat(chat_id).await?;
    ctx.db.delete_chat(chat_id).await?;
    Ok(())
}

/// Returns the caller's saved contacts with live presence profiles.
pub async fn get_contacts() -> Result<Vec<ContactDto>, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).get_contacts().await
}

/// Adds another user to the caller's contacts.
pub async fn add_contact(
    contact_user_id: Uuid,
    nickname: Option<String>,
) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx)
        .add_contact(contact_user_id, nickname)
        .await
}

/// Fetches semantic threads for `chat_id` (write-through SQLite cache with offline fallback).
pub async fn get_chat_threads(chat_id: Uuid) -> Result<Vec<ThreadDto>, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    match ApiClient::new(ctx.clone()).get_chat_threads(chat_id).await {
        Ok(threads) => {
            let _ = ctx
                .db
                .replace_chat_threads(chat_id, threads.clone())
                .await;
            Ok(threads)
        }
        Err(ContextaError::Network(err)) => {
            let cached = ctx.db.list_threads(chat_id).await?;
            if cached.is_empty() {
                Err(ContextaError::Network(err))
            } else {
                Ok(cached)
            }
        }
        Err(err) => Err(err),
    }
}

/// Generates an on-demand concise catch-up summary of recent unread/latest messages in a chat.
pub async fn get_chat_catchup(chat_id: Uuid) -> Result<ChatCatchupDto, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).get_chat_catchup(chat_id).await
}

/// Dismisses a persisted Digital Twin `TwinNeedsOwner` handoff banner for `chat_id`.
pub async fn dismiss_chat_handoff(chat_id: Uuid) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).dismiss_chat_handoff(chat_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn set_twin_for_chats_validates_non_empty_list() {
        assert!(matches!(
            set_twin_for_chats(vec![], true).await,
            Err(ContextaError::Validation(_))
        ));
    }
}
