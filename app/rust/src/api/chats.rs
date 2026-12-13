use chrono::Utc;
use contexta_common::{
    AttachmentDto, ChatInfoDto, ChatKind, ChatSummary, ContextaError, MemoryItemDto, MemoryKind,
    SharedLinkDto, UserProfile,
};
use uuid::Uuid;

/// Returns the current user's chat list sorted by most recent activity.
pub async fn get_chats() -> Result<Vec<ChatSummary>, ContextaError> {
    let now = Utc::now();
    Ok(vec![
        ChatSummary {
            id: Uuid::new_v4(),
            kind: ChatKind::Direct,
            title: "Alice Mercer".to_owned(),
            avatar_url: None,
            last_message_preview: Some("Let's sync on the Stage 0 contracts.".to_owned()),
            last_message_at: Some(now),
            unread_count: 1,
            twin_enabled: true,
            is_muted: false,
            is_archived: false,
        },
        ChatSummary {
            id: Uuid::new_v4(),
            kind: ChatKind::Group,
            title: "Contexta Engineering".to_owned(),
            avatar_url: None,
            last_message_preview: Some("pgvector HNSW index is ready.".to_owned()),
            last_message_at: Some(now),
            unread_count: 0,
            twin_enabled: false,
            is_muted: false,
            is_archived: false,
        },
    ])
}

/// Returns detailed chat profile info and dynamic tab lists for a given chat.
pub async fn get_chat_info(chat_id: Uuid) -> Result<ChatInfoDto, ContextaError> {
    let now = Utc::now();
    let chat = ChatSummary {
        id: chat_id,
        kind: ChatKind::Direct,
        title: "Alice Mercer".to_owned(),
        avatar_url: None,
        last_message_preview: Some("Let's sync on the Stage 0 contracts.".to_owned()),
        last_message_at: Some(now),
        unread_count: 0,
        twin_enabled: true,
        is_muted: false,
        is_archived: false,
    };

    Ok(ChatInfoDto {
        chat,
        peer_profile: Some(UserProfile {
            id: Uuid::new_v4(),
            phone: "+15550109999".to_owned(),
            first_name: Some("Alice".to_owned()),
            last_name: Some("Mercer".to_owned()),
            display_name: Some("Alice Mercer".to_owned()),
            username: Some("alice".to_owned()),
            bio: Some("Product & AI Systems".to_owned()),
            birthday: None,
            avatar_url: None,
            is_profile_complete: true,
            is_online: true,
            last_seen_at: Some(now),
        }),
        description: Some("Direct conversation".to_owned()),
        member_count: 2,
        memories: vec![MemoryItemDto {
            id: Uuid::new_v4(),
            chat_id,
            source_message_id: None,
            kind: MemoryKind::Task,
            content: "Finalize Flutter bindings for MVP".to_owned(),
            is_done: false,
            due_at: None,
            created_at: now,
        }],
        media: vec![AttachmentDto {
            url: "https://cdn.contexta.app/media/architecture.png".to_owned(),
            mime_type: "image/png".to_owned(),
            file_name: Some("architecture.png".to_owned()),
            size_bytes: 128_000,
            duration_ms: None,
        }],
        files: vec![AttachmentDto {
            url: "https://cdn.contexta.app/files/stage0-spec.pdf".to_owned(),
            mime_type: "application/pdf".to_owned(),
            file_name: Some("stage0-spec.pdf".to_owned()),
            size_bytes: 256_000,
            duration_ms: None,
        }],
        links: vec![SharedLinkDto {
            message_id: Uuid::new_v4(),
            url: "https://contexta.app".to_owned(),
            title: Some("Contexta".to_owned()),
            created_at: now,
        }],
        shared_groups: vec![ChatSummary {
            id: Uuid::new_v4(),
            kind: ChatKind::Group,
            title: "Contexta Engineering".to_owned(),
            avatar_url: None,
            last_message_preview: None,
            last_message_at: Some(now),
            unread_count: 0,
            twin_enabled: false,
            is_muted: false,
            is_archived: false,
        }],
    })
}

/// Enables or disables the digital twin for the specified list of chat IDs.
pub async fn set_twin_for_chats(chat_ids: Vec<Uuid>, _enabled: bool) -> Result<(), ContextaError> {
    if chat_ids.is_empty() {
        return Err(ContextaError::Validation(
            "chat_ids must contain at least one chat ID".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn get_chats_returns_stub_summaries() {
        let chats = get_chats().await.expect("get_chats");
        assert!(!chats.is_empty());
        assert!(chats.iter().any(|c| c.kind == ChatKind::Direct));
        assert!(chats.iter().any(|c| c.kind == ChatKind::Group));
    }

    #[tokio::test]
    async fn get_chat_info_preserves_chat_id_and_populates_tabs() {
        let chat_id = Uuid::new_v4();
        let info = get_chat_info(chat_id).await.expect("get_chat_info");
        assert_eq!(info.chat.id, chat_id);
        assert!(!info.memories.is_empty());
        assert!(!info.media.is_empty());
        assert!(!info.files.is_empty());
        assert!(!info.links.is_empty());
        assert!(!info.shared_groups.is_empty());
    }

    #[tokio::test]
    async fn set_twin_for_chats_validates_non_empty_list() {
        assert!(set_twin_for_chats(vec![Uuid::new_v4()], true).await.is_ok());
        assert!(matches!(
            set_twin_for_chats(vec![], true).await,
            Err(ContextaError::Validation(_))
        ));
    }
}
