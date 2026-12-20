use contexta_common::{
    ContextaError, MemoryItemDto, MemoryKind, MemoryVisibility, SearchQueryMode, SearchResponseDto,
};
use uuid::Uuid;

use crate::http::ApiClient;
use crate::runtime::ClientRuntime;

/// Searches messages globally or within a specific chat using exact (`"..."`) or semantic mode.
pub async fn search(
    query: String,
    chat_id: Option<Uuid>,
) -> Result<SearchResponseDto, ContextaError> {
    let parsed = SearchQueryMode::parse(&query);
    if parsed.query.is_empty() {
        return Ok(SearchResponseDto {
            mode: parsed.mode,
            ai_answer: None,
            citations: Vec::new(),
            results: Vec::new(),
        });
    }

    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx).search(&query, chat_id).await
}

/// Marks an extracted chat memory item (such as a task) as completed or incomplete and syncs cache.
pub async fn toggle_memory_done(
    memory_id: Uuid,
    is_done: bool,
) -> Result<MemoryItemDto, ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    let updated = ApiClient::new(ctx.clone())
        .toggle_memory_done(memory_id, is_done)
        .await?;
    ctx.db.upsert_memory(updated.clone()).await?;
    Ok(updated)
}

/// Manually pins a message or note into `chat_memories` (defaults to `chat_only` visibility).
pub async fn pin_memory(
    chat_id: Uuid,
    content: String,
    kind: Option<MemoryKind>,
    source_message_id: Option<Uuid>,
    visibility: Option<MemoryVisibility>,
) -> Result<MemoryItemDto, ContextaError> {
    let trimmed = content.trim().to_owned();
    if trimmed.is_empty() {
        return Err(ContextaError::Validation(
            "memory content cannot be empty".to_owned(),
        ));
    }
    let ctx = ClientRuntime::global().context().await?;
    let created = ApiClient::new(ctx.clone())
        .create_memory(chat_id, trimmed, kind, source_message_id, visibility)
        .await?;
    ctx.db.upsert_memory(created.clone()).await?;
    Ok(created)
}

/// Deletes a memory item from the chat and removes it from the local SQLite cache.
pub async fn delete_memory(memory_id: Uuid) -> Result<(), ContextaError> {
    let ctx = ClientRuntime::global().context().await?;
    ApiClient::new(ctx.clone()).delete_memory(memory_id).await?;
    let _ = ctx.db.delete_memory(memory_id).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn search_short_circuits_blank_and_empty_quoted_queries() {
        let blank = search("   ".to_owned(), None).await.expect("blank");
        assert!(blank.results.is_empty());
        assert_eq!(blank.mode, SearchQueryMode::Semantic);
        assert!(blank.ai_answer.is_none());

        let empty_quotes = search("\"\"".to_owned(), None).await.expect("empty quotes");
        assert!(empty_quotes.results.is_empty());
        assert_eq!(empty_quotes.mode, SearchQueryMode::Semantic);
    }
}
