//! Async-safe local SQLite cache backed by `rusqlite` and `tokio::task::spawn_blocking`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use contexta_common::{
    ChatSummary, ContextaError, DeliveryStatus, MemoryItemDto, MessageDto, MessageKind, ThreadDto,
    UserProfile,
};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS local_chats (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    avatar_url TEXT,
    last_message_preview TEXT,
    last_message_at_ms INTEGER,
    unread_count INTEGER NOT NULL DEFAULT 0,
    twin_enabled INTEGER NOT NULL DEFAULT 0,
    is_muted INTEGER NOT NULL DEFAULT 0,
    is_archived INTEGER NOT NULL DEFAULT 0,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_local_chats_last_msg
    ON local_chats (last_message_at_ms DESC);

CREATE TABLE IF NOT EXISTS local_messages (
    id TEXT PRIMARY KEY,
    chat_id TEXT NOT NULL,
    thread_id TEXT,
    created_at_ms INTEGER NOT NULL,
    delivery_status TEXT NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_local_messages_chat_time
    ON local_messages (chat_id, created_at_ms DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_local_messages_chat_thread_time
    ON local_messages (chat_id, thread_id, created_at_ms DESC, id DESC);

CREATE TABLE IF NOT EXISTS local_threads (
    id TEXT PRIMARY KEY,
    chat_id TEXT NOT NULL,
    last_message_at_ms INTEGER,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_local_threads_chat_time
    ON local_threads (chat_id, last_message_at_ms DESC);

CREATE TABLE IF NOT EXISTS local_memories (
    id TEXT PRIMARY KEY,
    chat_id TEXT NOT NULL,
    is_done INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_local_memories_chat_time
    ON local_memories (chat_id, created_at_ms DESC);

CREATE TABLE IF NOT EXISTS local_profile (
    singleton_id INTEGER PRIMARY KEY CHECK (singleton_id = 1),
    user_id TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
"#;

/// Thread-safe async handle to the local SQLite cache database.
#[derive(Clone)]
pub struct LocalDb {
    conn: Arc<Mutex<Connection>>,
}

impl std::fmt::Debug for LocalDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalDb").finish_non_exhaustive()
    }
}

fn db_err(context: &str, err: impl std::fmt::Display) -> ContextaError {
    ContextaError::Internal(format!("sqlite {context}: {err}"))
}

fn delivery_status_str(status: DeliveryStatus) -> &'static str {
    match status {
        DeliveryStatus::Sending => "sending",
        DeliveryStatus::Sent => "sent",
        DeliveryStatus::Delivered => "delivered",
        DeliveryStatus::Read => "read",
        DeliveryStatus::Failed => "failed",
    }
}

fn upsert_chat_stmt(conn: &Connection, chat: &ChatSummary) -> Result<(), ContextaError> {
    let payload = serde_json::to_string(chat).map_err(|e| db_err("serialize chat", e))?;
    let kind_str =
        serde_json::to_string(&chat.kind).map_err(|e| db_err("serialize chat kind", e))?;
    let last_msg_ms = chat.last_message_at.map(|dt| dt.timestamp_millis());
    conn.execute(
        r#"
        INSERT INTO local_chats (
            id, kind, title, avatar_url, last_message_preview, last_message_at_ms,
            unread_count, twin_enabled, is_muted, is_archived, payload_json
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        ON CONFLICT(id) DO UPDATE SET
            kind = excluded.kind,
            title = excluded.title,
            avatar_url = excluded.avatar_url,
            last_message_preview = excluded.last_message_preview,
            last_message_at_ms = excluded.last_message_at_ms,
            unread_count = excluded.unread_count,
            twin_enabled = excluded.twin_enabled,
            is_muted = excluded.is_muted,
            is_archived = excluded.is_archived,
            payload_json = excluded.payload_json
        "#,
        params![
            chat.id.to_string(),
            kind_str,
            chat.title,
            chat.avatar_url,
            chat.last_message_preview,
            last_msg_ms,
            i64::from(chat.unread_count),
            i32::from(chat.twin_enabled),
            i32::from(chat.is_muted),
            i32::from(chat.is_archived),
            payload,
        ],
    )
    .map_err(|e| db_err("upsert chat", e))?;
    Ok(())
}

fn format_message_preview(message: &MessageDto) -> Option<String> {
    if message.kind == MessageKind::Voice {
        return Some(
            match message
                .transcript
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(tr) => {
                    let clipped: String = tr.chars().take(40).collect();
                    if tr.chars().count() > 40 {
                        format!("🎤 {clipped}…")
                    } else {
                        format!("🎤 {clipped}")
                    }
                }
                None => "🎤 Голосовое сообщение".to_owned(),
            },
        );
    }
    message
        .text
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            message
                .transcript
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        })
}

fn upsert_message_stmt(conn: &Connection, message: &MessageDto) -> Result<(), ContextaError> {
    let payload = serde_json::to_string(message).map_err(|e| db_err("serialize message", e))?;
    let thread_str = message.thread_id.map(|id| id.to_string());
    let created_ms = message.created_at.timestamp_millis();
    let status_str = delivery_status_str(message.delivery_status);

    conn.execute(
        r#"
        INSERT INTO local_messages (id, chat_id, thread_id, created_at_ms, delivery_status, payload_json)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ON CONFLICT(id) DO UPDATE SET
            chat_id = excluded.chat_id,
            thread_id = excluded.thread_id,
            created_at_ms = excluded.created_at_ms,
            delivery_status = excluded.delivery_status,
            payload_json = excluded.payload_json
        "#,
        params![
            message.id.to_string(),
            message.chat_id.to_string(),
            thread_str,
            created_ms,
            status_str,
            payload,
        ],
    )
    .map_err(|e| db_err("upsert message", e))?;
    Ok(())
}

fn upsert_memory_stmt(conn: &Connection, memory: &MemoryItemDto) -> Result<(), ContextaError> {
    let payload = serde_json::to_string(memory).map_err(|e| db_err("serialize memory", e))?;
    conn.execute(
        r#"
        INSERT INTO local_memories (id, chat_id, is_done, created_at_ms, payload_json)
        VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT(id) DO UPDATE SET
            chat_id = excluded.chat_id,
            is_done = excluded.is_done,
            created_at_ms = excluded.created_at_ms,
            payload_json = excluded.payload_json
        "#,
        params![
            memory.id.to_string(),
            memory.chat_id.to_string(),
            i32::from(memory.is_done),
            memory.created_at.timestamp_millis(),
            payload,
        ],
    )
    .map_err(|e| db_err("upsert memory", e))?;
    Ok(())
}

impl LocalDb {
    /// Opens (or creates) a SQLite database at `db_path` (or `:memory:`) and runs auto-migrations.
    pub async fn open(db_path: String) -> Result<Self, ContextaError> {
        tokio::task::spawn_blocking(move || Self::open_sync(&db_path))
            .await
            .map_err(|err| db_err("task join", err))?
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
        .map_err(|err| db_err("open", err))?;

        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|err| db_err("pragma foreign_keys", err))?;
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|err| db_err("auto-migrate schema", err))?;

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
        .map_err(|err| db_err("task join", err))?
    }

    // -------------------------------------------------------------------------
    // Chats
    // -------------------------------------------------------------------------

    /// Returns `true` if `chat_id` is already present in `local_chats`.
    pub async fn has_chat(&self, chat_id: Uuid) -> Result<bool, ContextaError> {
        self.with_conn(move |conn| {
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM local_chats WHERE id = ?1",
                    params![chat_id.to_string()],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| db_err("check has_chat", e))?;
            Ok(exists.is_some())
        })
        .await
    }

    /// Upserts a single chat summary into `local_chats`.
    pub async fn upsert_chat(&self, chat: ChatSummary) -> Result<(), ContextaError> {
        self.with_conn(move |conn| upsert_chat_stmt(conn, &chat))
            .await
    }

    /// Upserts multiple chat summaries in a single transaction.
    pub async fn upsert_chats(&self, chats: Vec<ChatSummary>) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let tx = conn.transaction().map_err(|e| db_err("begin tx", e))?;
            for chat in &chats {
                upsert_chat_stmt(&tx, chat)?;
            }
            tx.commit().map_err(|e| db_err("commit tx", e))?;
            Ok(())
        })
        .await
    }

    /// Returns all cached chat summaries ordered by most recent message timestamp descending.
    pub async fn list_chats(&self) -> Result<Vec<ChatSummary>, ContextaError> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    r#"
                    SELECT payload_json
                    FROM local_chats
                    ORDER BY COALESCE(last_message_at_ms, 0) DESC, title ASC
                    "#,
                )
                .map_err(|e| db_err("prepare list_chats", e))?;

            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| db_err("query list_chats", e))?;

            let mut chats = Vec::new();
            for row in rows {
                let raw = row.map_err(|e| db_err("read chat row", e))?;
                let parsed: ChatSummary =
                    serde_json::from_str(&raw).map_err(|e| db_err("deserialize chat", e))?;
                chats.push(parsed);
            }
            Ok(chats)
        })
        .await
    }

    /// Updates `twin_enabled` for the specified cached chat IDs.
    pub async fn set_twin_for_chats(
        &self,
        chat_ids: Vec<Uuid>,
        enabled: bool,
    ) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let tx = conn.transaction().map_err(|e| db_err("begin tx", e))?;
            for chat_id in chat_ids {
                let id_str = chat_id.to_string();
                let existing: Option<String> = tx
                    .query_row(
                        "SELECT payload_json FROM local_chats WHERE id = ?1",
                        params![id_str],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| db_err("fetch chat for twin update", e))?;

                if let Some(raw) = existing {
                    let mut chat: ChatSummary =
                        serde_json::from_str(&raw).map_err(|e| db_err("deserialize chat", e))?;
                    chat.twin_enabled = enabled;
                    upsert_chat_stmt(&tx, &chat)?;
                }
            }
            tx.commit().map_err(|e| db_err("commit tx", e))?;
            Ok(())
        })
        .await
    }

    /// Removes a chat and its locally cached messages, threads, and memories.
    pub async fn delete_chat(&self, chat_id: Uuid) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let id_str = chat_id.to_string();
            let tx = conn.transaction().map_err(|e| db_err("begin tx", e))?;
            tx.execute("DELETE FROM local_chats WHERE id = ?1", params![&id_str])
                .map_err(|e| db_err("delete chat", e))?;
            tx.execute(
                "DELETE FROM local_messages WHERE chat_id = ?1",
                params![&id_str],
            )
            .map_err(|e| db_err("delete chat messages", e))?;
            tx.execute(
                "DELETE FROM local_threads WHERE chat_id = ?1",
                params![&id_str],
            )
            .map_err(|e| db_err("delete chat threads", e))?;
            tx.execute(
                "DELETE FROM local_memories WHERE chat_id = ?1",
                params![&id_str],
            )
            .map_err(|e| db_err("delete chat memories", e))?;
            tx.commit().map_err(|e| db_err("commit tx", e))?;
            Ok(())
        })
        .await
    }

    /// Clears all locally cached messages for a specific chat.
    pub async fn clear_chat_messages(&self, chat_id: Uuid) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            conn.execute(
                "DELETE FROM local_messages WHERE chat_id = ?1",
                params![chat_id.to_string()],
            )
            .map_err(|e| db_err("clear chat messages", e))?;
            Ok(())
        })
        .await
    }

    // -------------------------------------------------------------------------
    // Messages
    // -------------------------------------------------------------------------

    /// Upserts a single message into `local_messages` and updates `local_chats` preview if newer.
    pub async fn upsert_message(&self, message: MessageDto) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let tx = conn.transaction().map_err(|e| db_err("begin tx", e))?;
            upsert_message_stmt(&tx, &message)?;

            let chat_id_str = message.chat_id.to_string();
            if let Some(raw_chat) = tx
                .query_row(
                    "SELECT payload_json FROM local_chats WHERE id = ?1",
                    params![&chat_id_str],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|e| db_err("fetch chat for preview", e))?
            {
                let mut chat: ChatSummary =
                    serde_json::from_str(&raw_chat).map_err(|e| db_err("deserialize chat", e))?;
                let is_newer = chat
                    .last_message_at
                    .is_none_or(|prev| message.created_at >= prev);
                if is_newer {
                    chat.last_message_at = Some(message.created_at);
                    chat.last_message_preview = format_message_preview(&message)
                        .or_else(|| chat.last_message_preview.clone());
                    upsert_chat_stmt(&tx, &chat)?;
                }
            }

            tx.commit().map_err(|e| db_err("commit tx", e))?;
            Ok(())
        })
        .await
    }

    /// Upserts a batch of messages in a single transaction.
    pub async fn upsert_messages(&self, messages: Vec<MessageDto>) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let tx = conn.transaction().map_err(|e| db_err("begin tx", e))?;
            for msg in &messages {
                upsert_message_stmt(&tx, msg)?;
            }
            tx.commit().map_err(|e| db_err("commit tx", e))?;
            Ok(())
        })
        .await
    }

    /// Atomically replaces an optimistic `temp_id` message with the confirmed server message.
    pub async fn replace_message(
        &self,
        temp_id: Uuid,
        confirmed: MessageDto,
    ) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let tx = conn.transaction().map_err(|e| db_err("begin tx", e))?;
            tx.execute(
                "DELETE FROM local_messages WHERE id = ?1",
                params![temp_id.to_string()],
            )
            .map_err(|e| db_err("delete temp message", e))?;
            upsert_message_stmt(&tx, &confirmed)?;
            tx.commit().map_err(|e| db_err("commit tx", e))?;
            Ok(())
        })
        .await
    }

    /// Updates the delivery status of a cached message if present.
    pub async fn update_message_delivery_status(
        &self,
        message_id: Uuid,
        status: DeliveryStatus,
    ) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let id_str = message_id.to_string();
            let existing: Option<String> = conn
                .query_row(
                    "SELECT payload_json FROM local_messages WHERE id = ?1",
                    params![&id_str],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| db_err("fetch message for status update", e))?;

            if let Some(raw) = existing {
                let mut msg: MessageDto =
                    serde_json::from_str(&raw).map_err(|e| db_err("deserialize message", e))?;
                msg.delivery_status = status;
                upsert_message_stmt(conn, &msg)?;
            }
            Ok(())
        })
        .await
    }

    /// Removes a single message from `local_messages` and refreshes the parent chat preview.
    pub async fn delete_message(&self, message_id: Uuid) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let tx = conn.transaction().map_err(|e| db_err("begin tx", e))?;
            let id_str = message_id.to_string();
            let chat_id_str: Option<String> = tx
                .query_row(
                    "SELECT chat_id FROM local_messages WHERE id = ?1",
                    params![&id_str],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| db_err("lookup deleted message chat", e))?;

            tx.execute("DELETE FROM local_messages WHERE id = ?1", params![&id_str])
                .map_err(|e| db_err("delete message", e))?;

            if let Some(chat_str) = chat_id_str {
                if let Some(raw_chat) = tx
                    .query_row(
                        "SELECT payload_json FROM local_chats WHERE id = ?1",
                        params![&chat_str],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(|e| db_err("fetch chat after message delete", e))?
                {
                    let mut chat: ChatSummary = serde_json::from_str(&raw_chat)
                        .map_err(|e| db_err("deserialize chat", e))?;
                    let latest: Option<String> = tx
                        .query_row(
                            "SELECT payload_json FROM local_messages WHERE chat_id = ?1 ORDER BY created_at_ms DESC, id DESC LIMIT 1",
                            params![&chat_str],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(|e| db_err("fetch latest message after delete", e))?;
                    if let Some(raw_msg) = latest {
                        let msg: MessageDto = serde_json::from_str(&raw_msg)
                            .map_err(|e| db_err("deserialize latest message", e))?;
                        chat.last_message_at = Some(msg.created_at);
                        chat.last_message_preview = format_message_preview(&msg);
                    } else {
                        chat.last_message_at = None;
                        chat.last_message_preview = None;
                    }
                    upsert_chat_stmt(&tx, &chat)?;
                }
            }
            tx.commit().map_err(|e| db_err("commit tx", e))?;
            Ok(())
        })
        .await
    }

    /// Lists cached messages for `chat_id` ordered newest-first with cursor pagination and
    /// optional `thread_id` filtering.
    pub async fn list_messages(
        &self,
        chat_id: Uuid,
        thread_id: Option<Uuid>,
        before_id: Option<Uuid>,
        limit: u32,
    ) -> Result<Vec<MessageDto>, ContextaError> {
        self.with_conn(move |conn| {
            let chat_str = chat_id.to_string();
            let thread_str = thread_id.map(|id| id.to_string());

            let cursor: Option<(i64, String)> = match before_id {
                Some(bid) => {
                    let bid_str = bid.to_string();
                    conn.query_row(
                        "SELECT created_at_ms, id FROM local_messages WHERE id = ?1 AND chat_id = ?2",
                        params![&bid_str, &chat_str],
                        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
                    )
                    .optional()
                    .map_err(|e| db_err("lookup before_id cursor", e))?
                }
                None => None,
            };

            let (cursor_ms, cursor_id) = match cursor {
                Some((ms, id)) => (Some(ms), Some(id)),
                None => (None, None),
            };

            let mut stmt = conn
                .prepare(
                    r#"
                    SELECT payload_json
                    FROM local_messages
                    WHERE chat_id = ?1
                      AND (?2 IS NULL OR thread_id = ?2)
                      AND (
                          ?3 IS NULL
                          OR created_at_ms < ?3
                          OR (created_at_ms = ?3 AND id < ?4)
                      )
                    ORDER BY created_at_ms DESC, id DESC
                    LIMIT ?5
                    "#,
                )
                .map_err(|e| db_err("prepare list_messages", e))?;

            let rows = stmt
                .query_map(
                    params![
                        chat_str,
                        thread_str,
                        cursor_ms,
                        cursor_id,
                        i64::from(limit),
                    ],
                    |row| row.get::<_, String>(0),
                )
                .map_err(|e| db_err("query list_messages", e))?;

            let mut messages = Vec::new();
            for row in rows {
                let raw = row.map_err(|e| db_err("read message row", e))?;
                let parsed: MessageDto =
                    serde_json::from_str(&raw).map_err(|e| db_err("deserialize message", e))?;
                messages.push(parsed);
            }
            Ok(messages)
        })
        .await
    }

    // -------------------------------------------------------------------------
    // Threads
    // -------------------------------------------------------------------------

    /// Replaces all cached semantic threads for `chat_id` atomically so pruned/deleted threads
    /// are immediately removed from local SQLite.
    pub async fn replace_chat_threads(
        &self,
        chat_id: Uuid,
        threads: Vec<ThreadDto>,
    ) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let tx = conn
                .transaction()
                .map_err(|e| db_err("begin replace_chat_threads tx", e))?;
            tx.execute(
                "DELETE FROM local_threads WHERE chat_id = ?1",
                params![chat_id.to_string()],
            )
            .map_err(|e| db_err("clear local_threads for chat", e))?;
            for thread in threads {
                let payload =
                    serde_json::to_string(&thread).map_err(|e| db_err("serialize thread", e))?;
                tx.execute(
                    r#"
                    INSERT INTO local_threads (id, chat_id, last_message_at_ms, payload_json)
                    VALUES (?1, ?2, ?3, ?4)
                    "#,
                    params![
                        thread.id.to_string(),
                        thread.chat_id.to_string(),
                        thread.last_message_at.map(|dt| dt.timestamp_millis()),
                        payload,
                    ],
                )
                .map_err(|e| db_err("insert thread", e))?;
            }
            tx.commit()
                .map_err(|e| db_err("commit replace_chat_threads tx", e))?;
            Ok(())
        })
        .await
    }

    /// Upserts a semantic conversation thread into `local_threads`.
    pub async fn upsert_thread(&self, thread: ThreadDto) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let payload =
                serde_json::to_string(&thread).map_err(|e| db_err("serialize thread", e))?;
            conn.execute(
                r#"
                INSERT INTO local_threads (id, chat_id, last_message_at_ms, payload_json)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT(id) DO UPDATE SET
                    chat_id = excluded.chat_id,
                    last_message_at_ms = excluded.last_message_at_ms,
                    payload_json = excluded.payload_json
                "#,
                params![
                    thread.id.to_string(),
                    thread.chat_id.to_string(),
                    thread.last_message_at.map(|dt| dt.timestamp_millis()),
                    payload,
                ],
            )
            .map_err(|e| db_err("upsert thread", e))?;
            Ok(())
        })
        .await
    }

    /// Lists cached semantic threads for `chat_id` ordered by latest activity descending.
    pub async fn list_threads(&self, chat_id: Uuid) -> Result<Vec<ThreadDto>, ContextaError> {
        self.with_conn(move |conn| {
            let mut stmt = conn
                .prepare(
                    r#"
                    SELECT payload_json
                    FROM local_threads
                    WHERE chat_id = ?1
                    ORDER BY COALESCE(last_message_at_ms, 0) DESC, id ASC
                    "#,
                )
                .map_err(|e| db_err("prepare list_threads", e))?;

            let rows = stmt
                .query_map(params![chat_id.to_string()], |row| row.get::<_, String>(0))
                .map_err(|e| db_err("query list_threads", e))?;

            let mut threads = Vec::new();
            for row in rows {
                let raw = row.map_err(|e| db_err("read thread row", e))?;
                let parsed: ThreadDto =
                    serde_json::from_str(&raw).map_err(|e| db_err("deserialize thread", e))?;
                threads.push(parsed);
            }
            Ok(threads)
        })
        .await
    }

    // -------------------------------------------------------------------------
    // Memories
    // -------------------------------------------------------------------------

    /// Removes a deleted memory item from `local_memories`.
    pub async fn delete_memory(&self, memory_id: Uuid) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            conn.execute(
                "DELETE FROM local_memories WHERE id = ?1",
                params![memory_id.to_string()],
            )
            .map_err(|e| db_err("delete memory", e))?;
            Ok(())
        })
        .await
    }

    /// Upserts a single memory item into `local_memories`.
    pub async fn upsert_memory(&self, memory: MemoryItemDto) -> Result<(), ContextaError> {
        self.with_conn(move |conn| upsert_memory_stmt(conn, &memory))
            .await
    }

    /// Upserts a batch of memory items in a single transaction.
    pub async fn upsert_memories(&self, memories: Vec<MemoryItemDto>) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let tx = conn.transaction().map_err(|e| db_err("begin tx", e))?;
            for mem in &memories {
                upsert_memory_stmt(&tx, mem)?;
            }
            tx.commit().map_err(|e| db_err("commit tx", e))?;
            Ok(())
        })
        .await
    }

    /// Lists cached memory items for `chat_id` ordered newest-first.
    pub async fn list_memories(&self, chat_id: Uuid) -> Result<Vec<MemoryItemDto>, ContextaError> {
        self.with_conn(move |conn| {
            let mut stmt = conn
                .prepare(
                    r#"
                    SELECT payload_json
                    FROM local_memories
                    WHERE chat_id = ?1
                    ORDER BY created_at_ms DESC, id DESC
                    "#,
                )
                .map_err(|e| db_err("prepare list_memories", e))?;

            let rows = stmt
                .query_map(params![chat_id.to_string()], |row| row.get::<_, String>(0))
                .map_err(|e| db_err("query list_memories", e))?;

            let mut items = Vec::new();
            for row in rows {
                let raw = row.map_err(|e| db_err("read memory row", e))?;
                let parsed: MemoryItemDto =
                    serde_json::from_str(&raw).map_err(|e| db_err("deserialize memory", e))?;
                items.push(parsed);
            }
            Ok(items)
        })
        .await
    }

    /// Updates `is_done` on a cached memory item if present.
    pub async fn update_memory_done(
        &self,
        memory_id: Uuid,
        is_done: bool,
    ) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let id_str = memory_id.to_string();
            let existing: Option<String> = conn
                .query_row(
                    "SELECT payload_json FROM local_memories WHERE id = ?1",
                    params![&id_str],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| db_err("fetch memory for toggle", e))?;

            if let Some(raw) = existing {
                let mut item: MemoryItemDto =
                    serde_json::from_str(&raw).map_err(|e| db_err("deserialize memory", e))?;
                item.is_done = is_done;
                upsert_memory_stmt(conn, &item)?;
            }
            Ok(())
        })
        .await
    }

    // -------------------------------------------------------------------------
    // Profile & Sync State
    // -------------------------------------------------------------------------

    /// Persists the authenticated user's profile in `local_profile`.
    pub async fn save_profile(&self, profile: UserProfile) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            let payload =
                serde_json::to_string(&profile).map_err(|e| db_err("serialize profile", e))?;
            conn.execute(
                r#"
                INSERT INTO local_profile (singleton_id, user_id, payload_json, updated_at_ms)
                VALUES (1, ?1, ?2, ?3)
                ON CONFLICT(singleton_id) DO UPDATE SET
                    user_id = excluded.user_id,
                    payload_json = excluded.payload_json,
                    updated_at_ms = excluded.updated_at_ms
                "#,
                params![
                    profile.id.to_string(),
                    payload,
                    Utc::now().timestamp_millis(),
                ],
            )
            .map_err(|e| db_err("save profile", e))?;
            Ok(())
        })
        .await
    }

    /// Loads the cached user profile from `local_profile`, if present.
    pub async fn load_profile(&self) -> Result<Option<UserProfile>, ContextaError> {
        self.with_conn(|conn| {
            let existing: Option<String> = conn
                .query_row(
                    "SELECT payload_json FROM local_profile WHERE singleton_id = 1",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| db_err("load profile", e))?;

            match existing {
                Some(raw) => {
                    let parsed: UserProfile =
                        serde_json::from_str(&raw).map_err(|e| db_err("deserialize profile", e))?;
                    Ok(Some(parsed))
                }
                None => Ok(None),
            }
        })
        .await
    }

    /// Stores a key/value entry in `sync_state`.
    pub async fn set_sync_state(&self, key: String, value: String) -> Result<(), ContextaError> {
        self.with_conn(move |conn| {
            conn.execute(
                r#"
                INSERT INTO sync_state (key, value, updated_at_ms)
                VALUES (?1, ?2, ?3)
                ON CONFLICT(key) DO UPDATE SET
                    value = excluded.value,
                    updated_at_ms = excluded.updated_at_ms
                "#,
                params![key, value, Utc::now().timestamp_millis()],
            )
            .map_err(|e| db_err("set sync_state", e))?;
            Ok(())
        })
        .await
    }

    /// Reads a key from `sync_state`.
    pub async fn get_sync_state(&self, key: String) -> Result<Option<String>, ContextaError> {
        self.with_conn(move |conn| {
            conn.query_row(
                "SELECT value FROM sync_state WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| db_err("get sync_state", e))
        })
        .await
    }

    /// Clears all locally cached tables atomically.
    pub async fn clear_all(&self) -> Result<(), ContextaError> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(|e| db_err("begin tx", e))?;
            for table in [
                "local_chats",
                "local_messages",
                "local_threads",
                "local_memories",
                "local_profile",
                "sync_state",
            ] {
                tx.execute(&format!("DELETE FROM {table}"), [])
                    .map_err(|e| db_err("clear table", e))?;
            }
            tx.commit().map_err(|e| db_err("commit tx", e))?;
            Ok(())
        })
        .await
    }

    /// Level 0 zero-latency local phrase completer querying up to 500 of the current user's own
    /// human-sent messages (`sent_by_twin == false`) in SQLite, prioritizing `chat_id` first.
    pub async fn suggest_local_completion(
        &self,
        chat_id: Uuid,
        prefix: String,
    ) -> Result<Option<String>, ContextaError> {
        if prefix.trim().chars().count() < 3 {
            return Ok(None);
        }
        let chat_id_str = chat_id.to_string();

        self.with_conn(move |conn| {
            let my_user_id_str: Option<String> = conn
                .query_row(
                    "SELECT user_id FROM local_profile WHERE singleton_id = 1",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| db_err("load local_profile user_id", e))?;

            let Some(my_uid_str) = my_user_id_str else {
                return Ok(None);
            };
            let Ok(my_user_id) = Uuid::parse_str(&my_uid_str) else {
                return Ok(None);
            };

            let mut stmt = conn
                .prepare_cached(
                    r#"
                    SELECT chat_id, payload_json
                    FROM local_messages
                    ORDER BY CASE WHEN chat_id = ?1 THEN 0 ELSE 1 END, created_at_ms DESC
                    LIMIT 500
                    "#,
                )
                .map_err(|e| db_err("prepare local_completion", e))?;

            let rows = stmt
                .query_map(params![chat_id_str], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| db_err("query local_completion", e))?;

            let mut same_chat_candidates = Vec::new();
            let mut global_candidates = Vec::new();

            for row in rows {
                let (row_chat_id, json) = row.map_err(|e| db_err("read local_completion", e))?;
                let Ok(msg) = serde_json::from_str::<MessageDto>(&json) else {
                    continue;
                };
                if msg.sender_id != my_user_id || msg.sent_by_twin {
                    continue;
                }
                let Some(text) = msg.text.as_deref().map(str::trim).filter(|s| !s.is_empty())
                else {
                    continue;
                };
                if row_chat_id == chat_id_str {
                    same_chat_candidates.push(text.to_owned());
                } else {
                    global_candidates.push(text.to_owned());
                }
            }

            Ok(match_local_completion(
                &prefix,
                &same_chat_candidates,
                &global_candidates,
            ))
        })
        .await
    }
}

/// Normalizes text for full Unicode case-insensitive matching (including Cyrillic + `ё`/`е`).
fn normalize_for_match(input: &str) -> String {
    input.to_lowercase().replace('ё', "е")
}

/// Preserves the user's exact typed prefix casing while appending the matched suffix from `candidate`.
fn combine_prefix_with_suffix(prefix_trimmed_start: &str, candidate: &str) -> Option<String> {
    let prefix_chars = prefix_trimmed_start.chars().count();
    let cand_chars = candidate.chars().count();
    if cand_chars < prefix_chars + 2 {
        return None;
    }
    let suffix: String = candidate.chars().skip(prefix_chars).collect();
    if suffix.trim().is_empty() {
        return None;
    }
    Some(format!("{prefix_trimmed_start}{suffix}"))
}

/// Attempts a full-Unicode case-insensitive full-message prefix match against `candidates`.
fn find_prefix_match(prefix_trimmed_start: &str, candidates: &[String]) -> Option<String> {
    let prefix_norm = normalize_for_match(prefix_trimmed_start);
    for cand in candidates {
        let cand_norm = normalize_for_match(cand);
        if cand_norm.starts_with(&prefix_norm) {
            if let Some(full) = combine_prefix_with_suffix(prefix_trimmed_start, cand) {
                return Some(full);
            }
        }
    }
    None
}

/// Attempts a trailing 2-word suffix match against `candidates` (full-Unicode case-insensitive)
/// when full-message prefix matching finds no hit.
fn find_two_word_suffix_match(prefix_trimmed_start: &str, candidates: &[String]) -> Option<String> {
    let words: Vec<&str> = prefix_trimmed_start.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }
    let trailing_two = format!("{} {}", words[words.len() - 2], words[words.len() - 1]);
    let needle_norm = normalize_for_match(&trailing_two);
    if needle_norm.chars().count() < 4 {
        return None;
    }

    let has_trailing_space = prefix_trimmed_start.ends_with(char::is_whitespace);

    for cand in candidates {
        let cand_norm = normalize_for_match(cand);
        let Some(match_byte_idx) = cand_norm.find(&needle_norm) else {
            continue;
        };
        // Ensure the match starts on a word boundary inside `cand`.
        if match_byte_idx > 0 {
            let prev_char = cand_norm[..match_byte_idx].chars().next_back();
            if prev_char.is_some_and(|c| c.is_alphanumeric()) {
                continue;
            }
        }
        // Compute character index into the original `cand` cleanly (safe for Unicode/Cyrillic).
        let chars_before = cand_norm[..match_byte_idx].chars().count();
        let needle_chars = needle_norm.chars().count();
        let remainder: String = cand.chars().skip(chars_before + needle_chars).collect();
        let trimmed_remainder = remainder.trim_end();
        if trimmed_remainder.trim().chars().count() < 2 {
            continue;
        }
        // Only match if remainder starts cleanly (whitespace or punctuation), not mid-word.
        let first_rem = trimmed_remainder.chars().next();
        if first_rem.is_some_and(|c| c.is_alphanumeric()) {
            continue;
        }

        let cleaned_remainder = if has_trailing_space {
            trimmed_remainder.trim_start()
        } else {
            trimmed_remainder
        };
        if cleaned_remainder.trim().chars().count() < 2 {
            continue;
        }
        return Some(format!("{prefix_trimmed_start}{cleaned_remainder}"));
    }

    None
}

/// Pure Level 0 completion matcher prioritizing `same_chat` candidates over `global` candidates.
pub fn match_local_completion(
    prefix: &str,
    same_chat: &[String],
    global: &[String],
) -> Option<String> {
    if prefix.trim().chars().count() < 3 {
        return None;
    }
    let prefix_trimmed_start = prefix.trim_start();

    find_prefix_match(prefix_trimmed_start, same_chat)
        .or_else(|| find_prefix_match(prefix_trimmed_start, global))
        .or_else(|| find_two_word_suffix_match(prefix_trimmed_start, same_chat))
        .or_else(|| find_two_word_suffix_match(prefix_trimmed_start, global))
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone};
    use contexta_common::{ChatKind, MemoryKind, MessageKind};

    use super::*;

    fn base_time() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 13, 12, 0, 0).unwrap()
    }

    fn make_chat(id: Uuid, title: &str, ts_offset_secs: i64) -> ChatSummary {
        ChatSummary {
            id,
            kind: ChatKind::Direct,
            title: title.to_owned(),
            avatar_url: None,
            last_message_preview: Some(format!("Hi {title}")),
            last_message_at: Some(base_time() + Duration::seconds(ts_offset_secs)),
            unread_count: 1,
            twin_enabled: false,
            is_muted: false,
            is_archived: false,
            is_online: false,
            last_seen_at: None,
            needs_owner_reason: None,
            needs_owner_message_id: None,
            is_blocked: false,
        }
    }

    fn make_msg(
        chat_id: Uuid,
        thread_id: Option<Uuid>,
        text: &str,
        ts_offset_secs: i64,
    ) -> MessageDto {
        MessageDto {
            id: Uuid::new_v4(),
            chat_id,
            sender_id: Uuid::new_v4(),
            thread_id,
            reply_to_id: None,
            kind: MessageKind::Text,
            text: Some(text.to_owned()),
            transcript: None,
            sent_by_twin: false,
            delivery_status: DeliveryStatus::Sent,
            attachment: None,
            created_at: base_time() + Duration::seconds(ts_offset_secs),
            edited_at: None,
        }
    }

    #[tokio::test]
    async fn chats_crud_ordering_and_twin_toggle() {
        let db = LocalDb::open(":memory:".to_owned()).await.expect("open db");
        let c1 = Uuid::new_v4();
        let c2 = Uuid::new_v4();

        db.upsert_chats(vec![make_chat(c1, "Older", 10), make_chat(c2, "Newer", 20)])
            .await
            .expect("upsert chats");

        let listed = db.list_chats().await.expect("list chats");
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].id, c2);
        assert_eq!(listed[1].id, c1);

        db.set_twin_for_chats(vec![c1, c2], true)
            .await
            .expect("toggle twin");
        let updated = db.list_chats().await.expect("list updated");
        assert!(updated.iter().all(|c| c.twin_enabled));

        db.delete_chat(c1).await.expect("delete chat");
        let after_delete = db.list_chats().await.expect("list after delete");
        assert_eq!(after_delete.len(), 1);
        assert_eq!(after_delete[0].id, c2);
    }

    #[tokio::test]
    async fn messages_pagination_thread_filter_and_optimistic_replacement() {
        let db = LocalDb::open(":memory:".to_owned()).await.expect("open db");
        let chat_id = Uuid::new_v4();
        let thread_a = Uuid::new_v4();
        let thread_b = Uuid::new_v4();

        let m1 = make_msg(chat_id, Some(thread_a), "one", 1);
        let m2 = make_msg(chat_id, Some(thread_a), "two", 2);
        let m3 = make_msg(chat_id, Some(thread_b), "three", 3);
        let m4 = make_msg(chat_id, Some(thread_a), "four", 4);

        db.upsert_messages(vec![m1.clone(), m2.clone(), m3.clone(), m4.clone()])
            .await
            .expect("upsert messages");

        // Page 1 (limit 2) -> m4, m3
        let page1 = db
            .list_messages(chat_id, None, None, 2)
            .await
            .expect("page 1");
        assert_eq!(page1.len(), 2);
        assert_eq!(page1[0].id, m4.id);
        assert_eq!(page1[1].id, m3.id);

        // Page 2 (before m3, limit 2) -> m2, m1
        let page2 = db
            .list_messages(chat_id, None, Some(m3.id), 2)
            .await
            .expect("page 2");
        assert_eq!(page2.len(), 2);
        assert_eq!(page2[0].id, m2.id);
        assert_eq!(page2[1].id, m1.id);

        // Thread filter -> only thread_a messages (m4, m2, m1)
        let thread_msgs = db
            .list_messages(chat_id, Some(thread_a), None, 10)
            .await
            .expect("thread messages");
        assert_eq!(thread_msgs.len(), 3);
        assert!(thread_msgs.iter().all(|m| m.thread_id == Some(thread_a)));

        // Optimistic Sending -> confirmed replacement & status update
        let mut temp_msg = make_msg(chat_id, None, "sending...", 5);
        temp_msg.delivery_status = DeliveryStatus::Sending;
        db.upsert_message(temp_msg.clone())
            .await
            .expect("insert temp");

        let confirmed = make_msg(chat_id, None, "sending...", 5);
        db.replace_message(temp_msg.id, confirmed.clone())
            .await
            .expect("replace message");

        db.update_message_delivery_status(confirmed.id, DeliveryStatus::Read)
            .await
            .expect("update status");

        let latest = db
            .list_messages(chat_id, None, None, 1)
            .await
            .expect("latest");
        assert_eq!(latest[0].id, confirmed.id);
        assert_eq!(latest[0].delivery_status, DeliveryStatus::Read);

        db.delete_message(confirmed.id).await.expect("delete msg");
        let after_del = db.list_messages(chat_id, None, None, 10).await.unwrap();
        assert_eq!(after_del.len(), 4);
    }

    #[tokio::test]
    async fn threads_memories_profile_sync_state_and_clear_all() {
        let db = LocalDb::open(":memory:".to_owned()).await.expect("open db");
        let chat_id = Uuid::new_v4();

        let thread = ThreadDto {
            id: Uuid::new_v4(),
            chat_id,
            title: "Architecture".to_owned(),
            summary: Some("SQLite cache".to_owned()),
            color_idx: 0,
            message_count: 4,
            last_message_at: Some(base_time()),
        };
        db.upsert_thread(thread.clone())
            .await
            .expect("upsert thread");
        let threads = db.list_threads(chat_id).await.expect("list threads");
        assert_eq!(threads, vec![thread]);

        let memory = MemoryItemDto {
            id: Uuid::new_v4(),
            chat_id,
            source_message_id: None,
            kind: MemoryKind::Task,
            content: "Ship Stage 2".to_owned(),
            visibility: contexta_common::MemoryVisibility::ChatOnly,
            is_done: false,
            due_at: None,
            created_at: base_time(),
        };
        db.upsert_memory(memory.clone())
            .await
            .expect("upsert memory");
        db.update_memory_done(memory.id, true)
            .await
            .expect("toggle memory");
        let memories = db.list_memories(chat_id).await.expect("list memories");
        assert_eq!(memories.len(), 1);
        assert!(memories[0].is_done);

        let profile = UserProfile {
            id: Uuid::new_v4(),
            phone: "+15550101234".to_owned(),
            first_name: Some("Alice".to_owned()),
            last_name: None,
            display_name: Some("Alice".to_owned()),
            username: Some("alice".to_owned()),
            bio: None,
            birthday: None,
            avatar_url: None,
            gender: contexta_common::UserGender::Female,
            is_profile_complete: true,
            is_online: true,
            last_seen_at: Some(base_time()),
        };
        db.save_profile(profile.clone())
            .await
            .expect("save profile");
        assert_eq!(db.load_profile().await.expect("load"), Some(profile));

        db.set_sync_state("cursor".to_owned(), "42".to_owned())
            .await
            .expect("set sync state");
        assert_eq!(
            db.get_sync_state("cursor".to_owned()).await.expect("get"),
            Some("42".to_owned())
        );

        db.clear_all().await.expect("clear all");
        assert!(db.list_chats().await.unwrap().is_empty());
        assert!(db
            .list_messages(chat_id, None, None, 10)
            .await
            .unwrap()
            .is_empty());
        assert!(db.list_threads(chat_id).await.unwrap().is_empty());
        assert!(db.list_memories(chat_id).await.unwrap().is_empty());
        assert!(db.load_profile().await.unwrap().is_none());
        assert!(db
            .get_sync_state("cursor".to_owned())
            .await
            .unwrap()
            .is_none());
    }

    #[test]
    fn voice_message_preview_formats_with_microphone_emoji() {
        let mut msg = MessageDto {
            id: Uuid::new_v4(),
            chat_id: Uuid::new_v4(),
            sender_id: Uuid::new_v4(),
            thread_id: None,
            reply_to_id: None,
            kind: MessageKind::Voice,
            text: None,
            transcript: None,
            sent_by_twin: false,
            delivery_status: DeliveryStatus::Sent,
            attachment: None,
            created_at: base_time(),
            edited_at: None,
        };
        assert_eq!(
            format_message_preview(&msg).as_deref(),
            Some("🎤 Голосовое сообщение")
        );

        msg.transcript = Some("Короткая заметка".to_owned());
        assert_eq!(
            format_message_preview(&msg).as_deref(),
            Some("🎤 Короткая заметка")
        );

        msg.transcript =
            Some("Очень длинная расшифровка голосового сообщения о встрече завтра".to_owned());
        assert_eq!(
            format_message_preview(&msg).as_deref(),
            Some("🎤 Очень длинная расшифровка голосового соо…")
        );
    }

    #[tokio::test]
    async fn local_completion_matches_prefix_excludes_twin_and_prioritizes_current_chat() {
        let db = LocalDb::open(":memory:".to_owned()).await.expect("open db");
        let me_id = Uuid::new_v4();
        let peer_id = Uuid::new_v4();
        let chat_a = Uuid::new_v4();
        let chat_b = Uuid::new_v4();

        let profile = UserProfile {
            id: me_id,
            phone: "+15550101234".to_owned(),
            first_name: Some("Timur".to_owned()),
            last_name: None,
            display_name: Some("Timur".to_owned()),
            username: Some("timur".to_owned()),
            bio: None,
            birthday: None,
            avatar_url: None,
            gender: contexta_common::UserGender::Male,
            is_profile_complete: true,
            is_online: true,
            last_seen_at: None,
        };
        db.save_profile(profile).await.expect("save profile");

        let mk = |chat_id: Uuid, sender_id: Uuid, text: &str, sent_by_twin: bool, offset: i64| {
            MessageDto {
                id: Uuid::new_v4(),
                chat_id,
                sender_id,
                thread_id: None,
                reply_to_id: None,
                kind: MessageKind::Text,
                text: Some(text.to_owned()),
                transcript: None,
                sent_by_twin,
                delivery_status: DeliveryStatus::Sent,
                attachment: None,
                created_at: base_time() + Duration::seconds(offset),
                edited_at: None,
            }
        };

        // Older message in chat_a, newer message in chat_b, twin message in chat_a, peer message in chat_a
        db.upsert_messages(vec![
            mk(chat_a, me_id, "Буду в офисе завтра в 10:00", false, 10),
            mk(
                chat_b,
                me_id,
                "Буду в офисе в пятницу после обеда",
                false,
                50,
            ),
            mk(chat_a, me_id, "Секретный автоответ двойника", true, 60),
            mk(
                chat_a,
                peer_id,
                "Сообщение собеседника для проверки",
                false,
                70,
            ),
            mk(
                chat_b,
                me_id,
                "Увидимся завтра на созвоне в 15:00",
                false,
                80,
            ),
        ])
        .await
        .expect("upsert messages");

        // < 3 chars returns None
        assert_eq!(
            db.suggest_local_completion(chat_a, "Бу".to_owned())
                .await
                .unwrap(),
            None
        );

        // Current-chat priority: chat_a message beats newer chat_b message!
        let hit_a = db
            .suggest_local_completion(chat_a, "буду в оф".to_owned())
            .await
            .unwrap();
        assert_eq!(hit_a.as_deref(), Some("буду в офисе завтра в 10:00"));

        // Global fallback when current chat has no match (plus trailing 2-word suffix match!)
        let hit_two_word = db
            .suggest_local_completion(chat_a, "Окей, увидимся завтра".to_owned())
            .await
            .unwrap();
        assert_eq!(
            hit_two_word.as_deref(),
            Some("Окей, увидимся завтра на созвоне в 15:00")
        );

        // sent_by_twin == true is strictly excluded
        assert_eq!(
            db.suggest_local_completion(chat_a, "Секрет".to_owned())
                .await
                .unwrap(),
            None
        );

        // Peer messages are strictly excluded
        assert_eq!(
            db.suggest_local_completion(chat_a, "Сообщение соб".to_owned())
                .await
                .unwrap(),
            None
        );

        // Cyrillic uppercase/lowercase + ё/е normalization + boundary space preservation
        let cyrillic_hit = match_local_completion(
            "ВСЕ ОТЛ",
            &["Всё отлично, увидимся вечером!".to_owned()],
            &[],
        );
        assert_eq!(
            cyrillic_hit.as_deref(),
            Some("ВСЕ ОТЛично, увидимся вечером!")
        );
        let space_preserved =
            match_local_completion("What will", &["What will you do tomorrow?".to_owned()], &[]);
        assert_eq!(
            space_preserved.as_deref(),
            Some("What will you do tomorrow?")
        );
        let trailing_space_no_glue = match_local_completion(
            "What will ",
            &["What will you do tomorrow?".to_owned()],
            &[],
        );
        assert_eq!(
            trailing_space_no_glue.as_deref(),
            Some("What will you do tomorrow?")
        );
    }
}
