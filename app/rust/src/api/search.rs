use contexta_common::{ContextaError, MemoryItemDto, SearchQueryMode, SearchResponseDto};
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
