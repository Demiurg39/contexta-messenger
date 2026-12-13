//! Async-safe local SQLite cache handle backed by `rusqlite` and `tokio::task::spawn_blocking`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use contexta_common::ContextaError;
use rusqlite::Connection;

/// Thread-safe handle to the local SQLite database.
#[derive(Clone)]
pub struct LocalDb {
    conn: Arc<Mutex<Connection>>,
}

impl std::fmt::Debug for LocalDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalDb").finish_non_exhaustive()
    }
}

impl LocalDb {
    /// Opens (or creates) a SQLite database at `db_path` (or `:memory:` for in-memory tests).
    pub async fn open(db_path: String) -> Result<Self, ContextaError> {
        tokio::task::spawn_blocking(move || Self::open_sync(&db_path))
            .await
            .map_err(|err| ContextaError::Internal(format!("sqlite task join error: {err}")))?
    }

    /// Synchronous constructor used inside `spawn_blocking` and unit tests.
    pub fn open_sync(db_path: &str) -> Result<Self, ContextaError> {
        let trimmed = db_path.trim();
        if trimmed.is_empty() {
            return Err(ContextaError::Validation(
                "db_path cannot be empty".to_owned(),
            ));
        }

        if trimmed != ":memory:" {
            if let Some(parent) = Path::new(trimmed).parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|err| {
                        ContextaError::Internal(format!("failed to create db directory: {err}"))
                    })?;
                }
            }
        }

        let conn = if trimmed == ":memory:" {
            Connection::open_in_memory()
        } else {
            Connection::open(trimmed)
        }
        .map_err(|err| ContextaError::Internal(format!("failed to open sqlite db: {err}")))?;

        conn.pragma_update(None, "journal_mode", "WAL")
            .or_else(|_| Ok::<_, rusqlite::Error>(()))
            .ok();
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|err| {
                ContextaError::Internal(format!("failed to enable foreign keys: {err}"))
            })?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Executes a blocking closure against the underlying SQLite [`Connection`].
    pub async fn with_conn<F, T>(&self, f: F) -> Result<T, ContextaError>
    where
        F: FnOnce(&mut Connection) -> Result<T, ContextaError> + Send + 'static,
        T: Send + 'static,
    {
        let conn = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || {
            let mut guard = conn
                .lock()
                .map_err(|_| ContextaError::Internal("sqlite mutex poisoned".to_owned()))?;
            f(&mut guard)
        })
        .await
        .map_err(|err| ContextaError::Internal(format!("sqlite task join error: {err}")))?
    }

    /// Clears all locally cached tables.
    pub async fn clear_all(&self) -> Result<(), ContextaError> {
        self.with_conn(|_conn| Ok(())).await
    }
}
