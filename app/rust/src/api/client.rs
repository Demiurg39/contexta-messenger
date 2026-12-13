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
pub async fn set_auth_token(token: Option<String>) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ctx.set_auth_token(token).await;
    Ok(())
}

/// Clears all locally cached SQLite records (chats, messages, threads, memories, profile, sync state).
pub async fn clear_local_cache() -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ctx.db.clear_all().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn init_set_token_and_clear_cache_lifecycle() {
        init_client(
            "http://127.0.0.1:3000".to_owned(),
            ":memory:".to_owned(),
            Some("initial-token".to_owned()),
        )
        .await
        .expect("init client");

        let ctx = ClientRuntime::global().context().await.expect("context");
        assert_eq!(ctx.auth_token().await.as_deref(), Some("initial-token"));

        set_auth_token(Some("refreshed-token".to_owned()))
            .await
            .expect("set token");
        assert_eq!(ctx.auth_token().await.as_deref(), Some("refreshed-token"));

        set_auth_token(None).await.expect("clear token");
        assert_eq!(ctx.auth_token().await, None);

        clear_local_cache().await.expect("clear cache");
    }
}
