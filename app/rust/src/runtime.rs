//! Thread-safe global runtime holding HTTP client, JWT auth token, local SQLite cache, and WebSocket cancellation state.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use contexta_common::{ClientEvent, ContextaError};
use tokio::sync::{mpsc, watch, RwLock};
use url::Url;

use crate::db::LocalDb;

/// Shared immutable/interior-mutable client state for an initialized session.
#[derive(Clone)]
pub struct ClientContext {
    pub base_url: Url,
    pub http: reqwest::Client,
    pub db: LocalDb,
    auth_token: Arc<RwLock<Option<String>>>,
    ws_cancel: Arc<RwLock<Option<watch::Sender<bool>>>>,
    ws_outbound: Arc<RwLock<Option<mpsc::Sender<ClientEvent>>>>,
}

impl std::fmt::Debug for ClientContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientContext")
            .field("base_url", &self.base_url.as_str())
            .finish_non_exhaustive()
    }
}

impl ClientContext {
    /// Creates a new [`ClientContext`] validating `server_url` and initializing SQLite at `db_path`.
    pub async fn new(
        server_url: &str,
        db_path: &str,
        auth_token: Option<String>,
    ) -> Result<Self, ContextaError> {
        let base_url = parse_server_url(server_url)?;
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|err| {
                ContextaError::Internal(format!("failed to build HTTP client: {err}"))
            })?;

        let db = LocalDb::open(db_path.to_owned()).await?;
        let normalized_token = normalize_token(auth_token);

        Ok(Self {
            base_url,
            http,
            db,
            auth_token: Arc::new(RwLock::new(normalized_token)),
            ws_cancel: Arc::new(RwLock::new(None)),
            ws_outbound: Arc::new(RwLock::new(None)),
        })
    }

    /// Returns the currently stored JWT auth token, if any.
    pub async fn auth_token(&self) -> Option<String> {
        self.auth_token.read().await.clone()
    }

    /// Updates or clears the stored JWT auth token.
    pub async fn set_auth_token(&self, token: Option<String>) {
        let mut guard = self.auth_token.write().await;
        *guard = normalize_token(token);
    }

    /// Cancels any active WebSocket reconnect loop and registers a fresh cancellation channel.
    pub async fn reset_ws_cancellation(&self) -> watch::Receiver<bool> {
        let (tx, rx) = watch::channel(false);
        let mut guard = self.ws_cancel.write().await;
        if let Some(prev) = guard.replace(tx) {
            let _ = prev.send(true);
        }
        rx
    }

    /// Signals any active WebSocket reconnect loop to stop cleanly.
    pub async fn cancel_ws(&self) {
        let mut guard = self.ws_cancel.write().await;
        if let Some(prev) = guard.take() {
            let _ = prev.send(true);
        }
        *self.ws_outbound.write().await = None;
    }

    /// Registers or clears the active WebSocket outbound channel for client-to-server events.
    pub async fn set_ws_outbound(&self, tx: Option<mpsc::Sender<ClientEvent>>) {
        *self.ws_outbound.write().await = tx;
    }

    /// Attempts to send a [`ClientEvent`] over the active WebSocket connection without blocking.
    /// Silently acts as a no-op if no WebSocket is currently connected.
    pub async fn send_ws_event(&self, event: ClientEvent) -> bool {
        let guard = self.ws_outbound.read().await;
        match guard.as_ref() {
            Some(tx) => tx.try_send(event).is_ok(),
            None => false,
        }
    }
}

/// Global thread-safe client runtime container.
pub struct ClientRuntime {
    inner: RwLock<Option<Arc<ClientContext>>>,
}

impl ClientRuntime {
    fn new() -> Self {
        Self {
            inner: RwLock::new(None),
        }
    }

    /// Returns the process-wide singleton [`ClientRuntime`].
    pub fn global() -> &'static Self {
        static RUNTIME: OnceLock<ClientRuntime> = OnceLock::new();
        RUNTIME.get_or_init(ClientRuntime::new)
    }

    /// Initializes (or re-initializes) the active [`ClientContext`], cancelling any previous WebSocket loop.
    pub async fn init(
        &self,
        server_url: &str,
        db_path: &str,
        auth_token: Option<String>,
    ) -> Result<Arc<ClientContext>, ContextaError> {
        let ctx = Arc::new(ClientContext::new(server_url, db_path, auth_token).await?);
        let mut guard = self.inner.write().await;
        if let Some(prev) = guard.replace(Arc::clone(&ctx)) {
            prev.cancel_ws().await;
        }
        Ok(ctx)
    }

    /// Returns the active [`ClientContext`] or an initialization error if [`init`] was not called.
    pub async fn context(&self) -> Result<Arc<ClientContext>, ContextaError> {
        self.inner.read().await.clone().ok_or_else(|| {
            ContextaError::Internal("client not initialized; call init_client first".to_owned())
        })
    }
}

/// Parses and validates an HTTP(S) base server URL.
pub fn parse_server_url(raw: &str) -> Result<Url, ContextaError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(ContextaError::Validation(
            "server_url cannot be empty".to_owned(),
        ));
    }

    let url = Url::parse(trimmed)
        .map_err(|err| ContextaError::Validation(format!("invalid server_url: {err}")))?;

    match url.scheme() {
        "http" | "https" => {}
        scheme => {
            return Err(ContextaError::Validation(format!(
                "server_url must use http or https scheme, got '{scheme}'"
            )));
        }
    }

    if url.host_str().is_none() {
        return Err(ContextaError::Validation(
            "server_url must include a host".to_owned(),
        ));
    }

    Ok(url)
}

fn normalize_token(token: Option<String>) -> Option<String> {
    token.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_server_url_accepts_http_and_https_and_rejects_invalid() {
        let http = parse_server_url("http://127.0.0.1:3000/").expect("http url");
        assert_eq!(http.as_str(), "http://127.0.0.1:3000/");

        let https = parse_server_url("https://api.contexta.app").expect("https url");
        assert_eq!(https.as_str(), "https://api.contexta.app/");

        assert!(parse_server_url("").is_err());
        assert!(parse_server_url("ftp://example.com").is_err());
        assert!(parse_server_url("not-a-url").is_err());
    }

    #[tokio::test]
    async fn client_context_manages_token_and_ws_cancellation() {
        let ctx = ClientContext::new(
            "http://127.0.0.1:3000",
            ":memory:",
            Some(" tok ".to_owned()),
        )
        .await
        .expect("create context");
        assert_eq!(ctx.auth_token().await.as_deref(), Some("tok"));

        ctx.set_auth_token(Some("  ".to_owned())).await;
        assert_eq!(ctx.auth_token().await, None);

        let rx1 = ctx.reset_ws_cancellation().await;
        assert!(!*rx1.borrow());
        let rx2 = ctx.reset_ws_cancellation().await;
        assert!(*rx1.borrow(), "previous WS channel should be cancelled");
        assert!(!*rx2.borrow());

        ctx.cancel_ws().await;
        assert!(*rx2.borrow());
    }
}
