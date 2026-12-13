//! Object storage abstraction and local filesystem implementation for avatars, attachments, and voice notes.

use std::path::{Component, Path, PathBuf};

use async_trait::async_trait;
use thiserror::Error;
use tokio::fs;

/// Errors returned by a [`StorageProvider`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StorageError {
    /// Storage key is empty, absolute, or attempts directory traversal.
    #[error("invalid storage key: {0}")]
    InvalidKey(String),
    /// Requested object does not exist.
    #[error("stored object not found: {0}")]
    NotFound(String),
    /// Underlying filesystem or object-store I/O failure.
    #[error("storage I/O error: {0}")]
    Io(String),
}

/// Trait abstracting binary blob storage (avatars, attachments, voice notes) so local disk or S3
/// implementations can be swapped cleanly.
#[async_trait]
pub trait StorageProvider: Send + Sync {
    /// Stores `bytes` under the relative `key` (creating intermediate directories if needed).
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StorageError>;

    /// Reads the raw bytes stored at `key`.
    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError>;

    /// Deletes the object at `key` (succeeds silently if already absent).
    async fn delete(&self, key: &str) -> Result<(), StorageError>;
}

/// Local filesystem [`StorageProvider`] storing blobs under a configured root directory.
#[derive(Debug, Clone)]
pub struct LocalDiskStorage {
    root: PathBuf,
}

impl LocalDiskStorage {
    /// Creates a new [`LocalDiskStorage`] rooted at `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Returns the configured storage root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Validates a relative storage key and resolves it inside `self.root`, preventing path traversal.
    pub fn resolve_path(&self, key: &str) -> Result<PathBuf, StorageError> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Err(StorageError::InvalidKey(key.to_owned()));
        }

        let rel = Path::new(trimmed);
        if rel.is_absolute() {
            return Err(StorageError::InvalidKey(key.to_owned()));
        }

        let mut clean = PathBuf::new();
        for component in rel.components() {
            match component {
                Component::Normal(part) => clean.push(part),
                _ => return Err(StorageError::InvalidKey(key.to_owned())),
            }
        }

        if clean.as_os_str().is_empty() {
            return Err(StorageError::InvalidKey(key.to_owned()));
        }

        Ok(self.root.join(clean))
    }
}

#[async_trait]
impl StorageProvider for LocalDiskStorage {
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StorageError> {
        let path = self.resolve_path(key)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .await
                .map_err(|err| StorageError::Io(err.to_string()))?;
        }
        fs::write(&path, bytes)
            .await
            .map_err(|err| StorageError::Io(err.to_string()))
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
        let path = self.resolve_path(key)?;
        match fs::read(&path).await {
            Ok(data) => Ok(data),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                Err(StorageError::NotFound(key.to_owned()))
            }
            Err(err) => Err(StorageError::Io(err.to_string())),
        }
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        let path = self.resolve_path(key)?;
        match fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(StorageError::Io(err.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tempfile::tempdir;

    use super::*;

    #[tokio::test]
    async fn local_disk_storage_put_get_delete_roundtrip() {
        let dir = tempdir().expect("create temp dir");
        let storage: Arc<dyn StorageProvider> = Arc::new(LocalDiskStorage::new(dir.path()));

        let key = "attachments/chat-1/voice.ogg";
        let payload = b"ogg-voice-payload";

        storage.put(key, payload).await.expect("put object");
        let fetched = storage.get(key).await.expect("get object");
        assert_eq!(fetched, payload);

        storage.delete(key).await.expect("delete object");
        assert_eq!(
            storage.get(key).await,
            Err(StorageError::NotFound(key.to_owned()))
        );
        // Deleting a non-existent key is idempotent.
        storage.delete(key).await.expect("idempotent delete");
    }

    #[tokio::test]
    async fn local_disk_storage_blocks_path_traversal_and_invalid_keys() {
        let dir = tempdir().expect("create temp dir");
        let storage = LocalDiskStorage::new(dir.path());

        for bad_key in [
            "",
            "   ",
            "/etc/passwd",
            "../secret.txt",
            "a/../../etc/hosts",
            "./a",
        ] {
            assert!(
                matches!(
                    storage.resolve_path(bad_key),
                    Err(StorageError::InvalidKey(_))
                ),
                "expected invalid key for {bad_key:?}"
            );
            assert!(matches!(
                storage.put(bad_key, b"x").await,
                Err(StorageError::InvalidKey(_))
            ));
        }
    }
}
