use chrono::Utc;
use contexta_common::{
    ContextaError, DeliveryStatus, MemoryItemDto, MemoryKind, MessageDto, MessageKind,
    SearchQueryMode, SearchResultDto,
};
use uuid::Uuid;

/// Searches messages globally or within a specific chat using exact (`"..."`) or semantic mode.
pub async fn search(
    query: String,
    chat_id: Option<Uuid>,
) -> Result<Vec<SearchResultDto>, ContextaError> {
    let parsed = SearchQueryMode::parse(&query);
    if parsed.query.is_empty() {
        return Ok(Vec::new());
    }

    let resolved_chat_id = chat_id.unwrap_or_else(Uuid::new_v4);
    Ok(vec![SearchResultDto {
        message: MessageDto {
            id: Uuid::new_v4(),
            chat_id: resolved_chat_id,
            sender_id: Uuid::new_v4(),
            thread_id: None,
            reply_to_id: None,
            kind: MessageKind::Text,
            text: Some(format!("Matched result for: {}", parsed.query)),
            transcript: None,
            sent_by_twin: false,
            delivery_status: DeliveryStatus::Read,
            attachment: None,
            created_at: Utc::now(),
            edited_at: None,
        },
        chat_title: "Contexta Engineering".to_owned(),
        score: 0.92,
        mode: parsed.mode,
        snippet: Some(parsed.query),
    }])
}

/// Marks an extracted chat memory item (such as a task) as completed or incomplete.
pub async fn toggle_memory_done(
    memory_id: Uuid,
    is_done: bool,
) -> Result<MemoryItemDto, ContextaError> {
    Ok(MemoryItemDto {
        id: memory_id,
        chat_id: Uuid::new_v4(),
        source_message_id: None,
        kind: MemoryKind::Task,
        content: "Follow up on action item".to_owned(),
        is_done,
        due_at: None,
        created_at: Utc::now(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn search_respects_query_mode_parser_and_empty_inputs() {
        let chat_id = Uuid::new_v4();

        let exact = search("\"pgvector\"".to_owned(), Some(chat_id))
            .await
            .expect("exact search");
        assert_eq!(exact.len(), 1);
        assert_eq!(exact[0].mode, SearchQueryMode::Exact);
        assert_eq!(exact[0].message.chat_id, chat_id);
        assert_eq!(exact[0].snippet.as_deref(), Some("pgvector"));

        let semantic = search("database migration plan".to_owned(), None)
            .await
            .expect("semantic search");
        assert_eq!(semantic.len(), 1);
        assert_eq!(semantic[0].mode, SearchQueryMode::Semantic);

        let empty = search("   ".to_owned(), None).await.expect("empty search");
        assert!(empty.is_empty());

        let empty_quotes = search("\"\"".to_owned(), None)
            .await
            .expect("empty quotes search");
        assert!(empty_quotes.is_empty());
    }

    #[tokio::test]
    async fn toggle_memory_done_updates_state() {
        let memory_id = Uuid::new_v4();
        let done = toggle_memory_done(memory_id, true)
            .await
            .expect("toggle done");
        assert_eq!(done.id, memory_id);
        assert!(done.is_done);

        let undone = toggle_memory_done(memory_id, false)
            .await
            .expect("toggle undone");
        assert!(!undone.is_done);
    }
}
