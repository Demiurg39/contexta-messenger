//! Core shared DTO structs, enums, and query parsers.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

fn default_true() -> bool {
    true
}

/// Grammatical/profile gender used for accurate language generation in Digital Twin responses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserGender {
    #[default]
    Unspecified,
    Male,
    Female,
    Other,
}

impl UserGender {
    /// Returns the canonical snake_case database/wire representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unspecified => "unspecified",
            Self::Male => "male",
            Self::Female => "female",
            Self::Other => "other",
        }
    }

    /// Parses a gender string, falling back to [`Self::Unspecified`] for unknown values.
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "male" => Self::Male,
            "female" => Self::Female,
            "other" => Self::Other,
            _ => Self::Unspecified,
        }
    }
}

/// Public profile information for a Contexta user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: Uuid,
    pub phone: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub display_name: Option<String>,
    pub username: Option<String>,
    pub bio: Option<String>,
    pub birthday: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub gender: UserGender,
    pub is_profile_complete: bool,
    pub is_online: bool,
    pub last_seen_at: Option<DateTime<Utc>>,
}

/// Authentication response returned after successful OTP verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthResultDto {
    pub access_token: String,
    pub is_new_user: bool,
    pub user: UserProfile,
}

/// Type of conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatKind {
    Direct,
    Group,
}

/// Summary representation of a chat for the chat list screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSummary {
    pub id: Uuid,
    pub kind: ChatKind,
    pub title: String,
    pub avatar_url: Option<String>,
    pub last_message_preview: Option<String>,
    pub last_message_at: Option<DateTime<Utc>>,
    pub unread_count: u32,
    pub twin_enabled: bool,
    pub is_muted: bool,
    pub is_archived: bool,
    #[serde(default)]
    pub is_online: bool,
    #[serde(default)]
    pub last_seen_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub needs_owner_reason: Option<String>,
    #[serde(default)]
    pub needs_owner_message_id: Option<Uuid>,
    #[serde(default)]
    pub is_blocked: bool,
}

/// Semantic topic thread grouped within a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadDto {
    pub id: Uuid,
    pub chat_id: Uuid,
    pub title: String,
    pub summary: Option<String>,
    #[serde(default)]
    pub color_idx: u8,
    pub message_count: u32,
    pub last_message_at: Option<DateTime<Utc>>,
}

/// Metadata describing a media, voice, or file attachment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentDto {
    pub url: String,
    pub mime_type: String,
    pub file_name: Option<String>,
    pub size_bytes: u64,
    pub duration_ms: Option<u32>,
}

/// Message payload kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    Text,
    Voice,
    Image,
    Video,
    File,
    System,
}

/// Message delivery lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    Sending,
    Sent,
    Delivered,
    Read,
    Failed,
}

/// Full message representation shared between backend and mobile client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageDto {
    pub id: Uuid,
    pub chat_id: Uuid,
    pub sender_id: Uuid,
    pub thread_id: Option<Uuid>,
    pub reply_to_id: Option<Uuid>,
    pub kind: MessageKind,
    pub text: Option<String>,
    pub transcript: Option<String>,
    pub sent_by_twin: bool,
    pub delivery_status: DeliveryStatus,
    pub attachment: Option<AttachmentDto>,
    pub created_at: DateTime<Utc>,
    pub edited_at: Option<DateTime<Utc>>,
}

/// Category of an AI-extracted chat memory item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    Decision,
    Task,
    Agreement,
    Fact,
    Deadline,
}

/// Privacy scope governing whether an extracted memory may be referenced outside its source chat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryVisibility {
    Shareable,
    #[default]
    ChatOnly,
    Secret,
}

impl MemoryVisibility {
    /// Returns the canonical snake_case database/wire representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shareable => "shareable",
            Self::ChatOnly => "chat_only",
            Self::Secret => "secret",
        }
    }

    /// Parses a visibility string, defaulting to [`Self::ChatOnly`] for safety.
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "shareable" => Self::Shareable,
            "secret" => Self::Secret,
            _ => Self::ChatOnly,
        }
    }
}

/// Structured memory item extracted from a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryItemDto {
    pub id: Uuid,
    pub chat_id: Uuid,
    pub source_message_id: Option<Uuid>,
    pub kind: MemoryKind,
    pub content: String,
    #[serde(default)]
    pub visibility: MemoryVisibility,
    pub is_done: bool,
    pub due_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// Strategy used to execute a search query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchQueryMode {
    /// Exact substring/trigram matching triggered by wrapping the query in double quotes.
    Exact,
    /// Vector semantic search used for natural-language queries.
    Semantic,
}

/// Result of parsing raw user search input into mode and normalized query text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedSearchQuery {
    pub mode: SearchQueryMode,
    pub query: String,
}

impl SearchQueryMode {
    /// Parses a raw user search query into a [`ParsedSearchQuery`].
    ///
    /// A query wrapped in a single pair of outer double quotes with non-empty inner content
    /// (for example, `"budget Q4"`) resolves to [`SearchQueryMode::Exact`] with the unquoted,
    /// trimmed phrase. All other queries—including empty quotes (`""`), whitespace-only quotes,
    /// unclosed quotes, and plain natural language—resolve to [`SearchQueryMode::Semantic`].
    pub fn parse(raw: &str) -> ParsedSearchQuery {
        let trimmed = raw.trim();

        if let Some(inner) = trimmed
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
        {
            let normalized_inner = inner.trim();
            if !normalized_inner.is_empty() && !normalized_inner.contains('"') {
                return ParsedSearchQuery {
                    mode: Self::Exact,
                    query: normalized_inner.to_owned(),
                };
            }

            if normalized_inner.is_empty() {
                return ParsedSearchQuery {
                    mode: Self::Semantic,
                    query: String::new(),
                };
            }
        }

        ParsedSearchQuery {
            mode: Self::Semantic,
            query: trimmed.to_owned(),
        }
    }
}

/// Single search hit returned by semantic or exact search.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResultDto {
    pub message: MessageDto,
    pub chat_title: String,
    #[serde(default)]
    pub sender_name: Option<String>,
    pub score: f32,
    pub mode: SearchQueryMode,
    pub snippet: Option<String>,
}

/// Top-level search response wrapping the resolved mode, optional AI summary, citations, and matched hits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResponseDto {
    pub mode: SearchQueryMode,
    pub ai_answer: Option<String>,
    #[serde(default)]
    pub citations: Vec<SearchResultDto>,
    pub results: Vec<SearchResultDto>,
}

/// Operating mode of a user's digital twin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TwinMode {
    Off,
    Suggest,
    AutoReply,
}

/// Outcome recorded when a user interacts with a Digital Twin ghost-text suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TwinFeedbackOutcome {
    Accepted,
    Edited,
    Dismissed,
}

impl TwinFeedbackOutcome {
    /// Returns the canonical snake_case database/wire representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Edited => "edited",
            Self::Dismissed => "dismissed",
        }
    }
}

/// Per-user digital twin configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwinSettingsDto {
    pub enabled: bool,
    pub mode: TwinMode,
    #[serde(default = "default_true")]
    pub ghost_text_enabled: bool,
    #[serde(default)]
    pub auto_reply_when_offline: bool,
    pub persona_prompt: String,
    pub active_from: Option<String>,
    pub active_until: Option<String>,
    pub auto_reply_delay_secs: u32,
    pub updated_at: DateTime<Utc>,
}

/// Severity classification for a fraud or phishing alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FraudSeverity {
    Low,
    Medium,
    High,
    Critical,
}

/// Fraud detection warning linked to a chat and optionally a specific message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FraudAlertDto {
    pub id: Uuid,
    pub chat_id: Uuid,
    pub message_id: Option<Uuid>,
    pub severity: FraudSeverity,
    pub category: String,
    pub reason: String,
    pub confidence: f32,
    pub is_dismissed: bool,
    pub created_at: DateTime<Utc>,
}

/// URL shared inside a conversation, surfaced in the chat info Links tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedLinkDto {
    pub message_id: Uuid,
    pub url: String,
    pub title: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Voice message item displayed in the dedicated "Voice" tab of chat info.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceMessageInfoDto {
    pub message_id: Uuid,
    pub sender_id: Uuid,
    pub sender_name: String,
    pub url: String,
    pub mime_type: String,
    pub duration_ms: Option<u32>,
    pub size_bytes: u64,
    pub transcript: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Member profile summary included in [`ChatInfoDto::members`] for group chats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMemberInfoDto {
    pub user_id: Uuid,
    pub display_name: String,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub role: String,
    pub is_online: bool,
    pub last_seen_at: Option<DateTime<Utc>>,
}

/// Detailed chat profile and dynamic tab collections (members, memories, media, voices, files, links, shared groups).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatInfoDto {
    pub chat: ChatSummary,
    pub peer_profile: Option<UserProfile>,
    pub description: Option<String>,
    pub member_count: u32,
    #[serde(default)]
    pub members: Vec<ChatMemberInfoDto>,
    pub memories: Vec<MemoryItemDto>,
    pub media: Vec<AttachmentDto>,
    #[serde(default)]
    pub voices: Vec<VoiceMessageInfoDto>,
    pub files: Vec<AttachmentDto>,
    pub links: Vec<SharedLinkDto>,
    pub shared_groups: Vec<ChatSummary>,
}

/// Contact entry linking a user's address-book contact to their live profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactDto {
    pub contact_user_id: Uuid,
    pub nickname: Option<String>,
    pub is_blocked: bool,
    pub profile: UserProfile,
}

/// On-demand concise catch-up summary of recent messages in a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatCatchupDto {
    pub chat_id: Uuid,
    pub bullets: Vec<String>,
    pub message_count: u32,
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn sample_time() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 13, 12, 0, 0).unwrap()
    }

    fn sample_user() -> UserProfile {
        UserProfile {
            id: Uuid::new_v4(),
            phone: "+15550101234".to_owned(),
            first_name: Some("Alice".to_owned()),
            last_name: Some("Mercer".to_owned()),
            display_name: Some("Alice Mercer".to_owned()),
            username: Some("alice".to_owned()),
            bio: Some("Building Contexta".to_owned()),
            birthday: Some("1995-04-12".to_owned()),
            avatar_url: Some("https://cdn.contexta.app/avatars/alice.png".to_owned()),
            gender: UserGender::Female,
            is_profile_complete: true,
            is_online: true,
            last_seen_at: Some(sample_time()),
        }
    }

    fn sample_chat_summary(kind: ChatKind) -> ChatSummary {
        ChatSummary {
            id: Uuid::new_v4(),
            kind,
            title: "Core Team".to_owned(),
            avatar_url: Some("https://cdn.contexta.app/chats/core.png".to_owned()),
            last_message_preview: Some("Ship Stage 0 today".to_owned()),
            last_message_at: Some(sample_time()),
            unread_count: 3,
            twin_enabled: true,
            is_muted: false,
            is_archived: false,
            is_online: true,
            last_seen_at: Some(sample_time()),
            needs_owner_reason: None,
            needs_owner_message_id: None,
            is_blocked: false,
        }
    }

    fn sample_attachment() -> AttachmentDto {
        AttachmentDto {
            url: "https://cdn.contexta.app/files/spec.pdf".to_owned(),
            mime_type: "application/pdf".to_owned(),
            file_name: Some("spec.pdf".to_owned()),
            size_bytes: 204_800,
            duration_ms: None,
        }
    }

    fn sample_message() -> MessageDto {
        MessageDto {
            id: Uuid::new_v4(),
            chat_id: Uuid::new_v4(),
            sender_id: Uuid::new_v4(),
            thread_id: Some(Uuid::new_v4()),
            reply_to_id: Some(Uuid::new_v4()),
            kind: MessageKind::Voice,
            text: None,
            transcript: Some("Let's finalize the pgvector schema".to_owned()),
            sent_by_twin: false,
            delivery_status: DeliveryStatus::Delivered,
            attachment: Some(AttachmentDto {
                url: "https://cdn.contexta.app/voice/clip.ogg".to_owned(),
                mime_type: "audio/ogg".to_owned(),
                file_name: Some("clip.ogg".to_owned()),
                size_bytes: 42_000,
                duration_ms: Some(12_500),
            }),
            created_at: sample_time(),
            edited_at: None,
        }
    }

    fn sample_memory() -> MemoryItemDto {
        MemoryItemDto {
            id: Uuid::new_v4(),
            chat_id: Uuid::new_v4(),
            source_message_id: Some(Uuid::new_v4()),
            kind: MemoryKind::Task,
            content: "Review Stage 0 PR".to_owned(),
            visibility: MemoryVisibility::Shareable,
            is_done: false,
            due_at: Some(sample_time()),
            created_at: sample_time(),
        }
    }

    fn assert_json_roundtrip<T>(value: &T)
    where
        T: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_string(value).expect("serialize DTO to JSON");
        let decoded: T = serde_json::from_str(&json).expect("deserialize DTO from JSON");
        assert_eq!(&decoded, value);
    }

    #[test]
    fn user_profile_and_auth_result_roundtrip() {
        let user = sample_user();
        assert_json_roundtrip(&user);

        let auth = AuthResultDto {
            access_token: "jwt-token-placeholder".to_owned(),
            is_new_user: true,
            user: user.clone(),
        };
        assert_json_roundtrip(&auth);

        let contact = ContactDto {
            contact_user_id: user.id,
            nickname: Some("Ali".to_owned()),
            is_blocked: false,
            profile: user,
        };
        assert_json_roundtrip(&contact);

        let catchup = ChatCatchupDto {
            chat_id: Uuid::new_v4(),
            bullets: vec![
                "Договорились сдать презентацию в пятницу.".to_owned(),
                "Мирон проверит сборку вечером.".to_owned(),
            ],
            message_count: 12,
        };
        assert_json_roundtrip(&catchup);
    }

    #[test]
    fn chat_thread_attachment_and_message_roundtrip() {
        assert_json_roundtrip(&ChatKind::Direct);
        assert_json_roundtrip(&ChatKind::Group);
        assert_json_roundtrip(&sample_chat_summary(ChatKind::Direct));

        let thread = ThreadDto {
            id: Uuid::new_v4(),
            chat_id: Uuid::new_v4(),
            title: "Database Architecture".to_owned(),
            summary: Some("Discussing pgvector HNSW indexes".to_owned()),
            color_idx: 2,
            message_count: 14,
            last_message_at: Some(sample_time()),
        };
        assert_json_roundtrip(&thread);

        assert_json_roundtrip(&sample_attachment());

        for kind in [
            MessageKind::Text,
            MessageKind::Voice,
            MessageKind::Image,
            MessageKind::Video,
            MessageKind::File,
            MessageKind::System,
        ] {
            assert_json_roundtrip(&kind);
        }

        for status in [
            DeliveryStatus::Sending,
            DeliveryStatus::Sent,
            DeliveryStatus::Delivered,
            DeliveryStatus::Read,
            DeliveryStatus::Failed,
        ] {
            assert_json_roundtrip(&status);
        }

        assert_json_roundtrip(&sample_message());
    }

    #[test]
    fn memory_search_twin_fraud_and_chat_info_roundtrip() {
        for kind in [
            MemoryKind::Decision,
            MemoryKind::Task,
            MemoryKind::Agreement,
            MemoryKind::Fact,
            MemoryKind::Deadline,
        ] {
            assert_json_roundtrip(&kind);
        }

        let memory = sample_memory();
        assert_json_roundtrip(&memory);

        let search_result = SearchResultDto {
            message: sample_message(),
            chat_title: "Core Team".to_owned(),
            sender_name: Some("Alice Johnson".to_owned()),
            score: 0.91,
            mode: SearchQueryMode::Semantic,
            snippet: Some("finalize the pgvector schema".to_owned()),
        };
        assert_json_roundtrip(&search_result);

        let search_response = SearchResponseDto {
            mode: SearchQueryMode::Semantic,
            ai_answer: Some("We decided to use pgvector HNSW.".to_owned()),
            citations: vec![search_result.clone()],
            results: vec![search_result],
        };
        assert_json_roundtrip(&search_response);

        let parsed = SearchQueryMode::parse("\"exact phrase\"");
        assert_json_roundtrip(&parsed);

        for mode in [TwinMode::Off, TwinMode::Suggest, TwinMode::AutoReply] {
            assert_json_roundtrip(&mode);
        }

        let twin = TwinSettingsDto {
            enabled: true,
            mode: TwinMode::AutoReply,
            ghost_text_enabled: true,
            auto_reply_when_offline: true,
            persona_prompt: "Reply concisely and politely".to_owned(),
            active_from: Some("09:00".to_owned()),
            active_until: Some("18:00".to_owned()),
            auto_reply_delay_secs: 45,
            updated_at: sample_time(),
        };
        assert_json_roundtrip(&twin);

        for gender in [
            UserGender::Unspecified,
            UserGender::Male,
            UserGender::Female,
            UserGender::Other,
        ] {
            assert_json_roundtrip(&gender);
            assert_eq!(UserGender::from_str_lossy(gender.as_str()), gender);
        }

        for visibility in [
            MemoryVisibility::Shareable,
            MemoryVisibility::ChatOnly,
            MemoryVisibility::Secret,
        ] {
            assert_json_roundtrip(&visibility);
            assert_eq!(
                MemoryVisibility::from_str_lossy(visibility.as_str()),
                visibility
            );
        }

        for outcome in [
            TwinFeedbackOutcome::Accepted,
            TwinFeedbackOutcome::Edited,
            TwinFeedbackOutcome::Dismissed,
        ] {
            assert_json_roundtrip(&outcome);
        }

        for severity in [
            FraudSeverity::Low,
            FraudSeverity::Medium,
            FraudSeverity::High,
            FraudSeverity::Critical,
        ] {
            assert_json_roundtrip(&severity);
        }

        let alert = FraudAlertDto {
            id: Uuid::new_v4(),
            chat_id: Uuid::new_v4(),
            message_id: Some(Uuid::new_v4()),
            severity: FraudSeverity::High,
            category: "phishing_link".to_owned(),
            reason: "Suspicious lookalike domain requesting OTP".to_owned(),
            confidence: 0.94,
            is_dismissed: false,
            created_at: sample_time(),
        };
        assert_json_roundtrip(&alert);

        let chat_info = ChatInfoDto {
            chat: sample_chat_summary(ChatKind::Direct),
            peer_profile: Some(sample_user()),
            description: Some("Direct conversation".to_owned()),
            member_count: 2,
            members: vec![ChatMemberInfoDto {
                user_id: Uuid::new_v4(),
                display_name: "Alice Mercer".to_owned(),
                username: Some("alice".to_owned()),
                avatar_url: None,
                role: "owner".to_owned(),
                is_online: true,
                last_seen_at: Some(sample_time()),
            }],
            memories: vec![memory],
            media: vec![AttachmentDto {
                url: "https://cdn.contexta.app/media/photo.jpg".to_owned(),
                mime_type: "image/jpeg".to_owned(),
                file_name: Some("photo.jpg".to_owned()),
                size_bytes: 512_000,
                duration_ms: None,
            }],
            voices: vec![VoiceMessageInfoDto {
                message_id: Uuid::new_v4(),
                sender_id: Uuid::new_v4(),
                sender_name: "Alice Mercer".to_owned(),
                url: "/api/v1/attachments/voice-1".to_owned(),
                mime_type: "audio/wav".to_owned(),
                duration_ms: Some(4200),
                size_bytes: 134_400,
                transcript: Some("Привет, созвонимся в 18:00".to_owned()),
                created_at: sample_time(),
            }],
            files: vec![sample_attachment()],
            links: vec![SharedLinkDto {
                message_id: Uuid::new_v4(),
                url: "https://contexta.app/docs".to_owned(),
                title: Some("Contexta Docs".to_owned()),
                created_at: sample_time(),
            }],
            shared_groups: vec![sample_chat_summary(ChatKind::Group)],
        };
        assert_json_roundtrip(&chat_info);
    }

    #[test]
    fn search_query_mode_parses_natural_language_as_semantic() {
        let parsed = SearchQueryMode::parse("when did we agree on the launch date?");
        assert_eq!(parsed.mode, SearchQueryMode::Semantic);
        assert_eq!(parsed.query, "when did we agree on the launch date?");
    }

    #[test]
    fn search_query_mode_parses_quoted_strings_as_exact() {
        let parsed = SearchQueryMode::parse("\"invoice #1042\"");
        assert_eq!(parsed.mode, SearchQueryMode::Exact);
        assert_eq!(parsed.query, "invoice #1042");
    }

    #[test]
    fn search_query_mode_trims_outer_and_inner_whitespace_for_quoted_strings() {
        let parsed = SearchQueryMode::parse("   \"  pgvector hnsw  \"   ");
        assert_eq!(parsed.mode, SearchQueryMode::Exact);
        assert_eq!(parsed.query, "pgvector hnsw");
    }

    #[test]
    fn search_query_mode_handles_empty_quotes_and_whitespace() {
        let empty_quotes = SearchQueryMode::parse("\"\"");
        assert_eq!(empty_quotes.mode, SearchQueryMode::Semantic);
        assert_eq!(empty_quotes.query, "");

        let spaced_quotes = SearchQueryMode::parse("  \"   \"  ");
        assert_eq!(spaced_quotes.mode, SearchQueryMode::Semantic);
        assert_eq!(spaced_quotes.query, "");

        let blank = SearchQueryMode::parse("   \t\n  ");
        assert_eq!(blank.mode, SearchQueryMode::Semantic);
        assert_eq!(blank.query, "");
    }

    #[test]
    fn search_query_mode_handles_unmatched_and_multiple_quotes() {
        let single_quote = SearchQueryMode::parse("\"");
        assert_eq!(single_quote.mode, SearchQueryMode::Semantic);
        assert_eq!(single_quote.query, "\"");

        let unclosed = SearchQueryMode::parse("\"hello world");
        assert_eq!(unclosed.mode, SearchQueryMode::Semantic);
        assert_eq!(unclosed.query, "\"hello world");

        let unopened = SearchQueryMode::parse("hello world\"");
        assert_eq!(unopened.mode, SearchQueryMode::Semantic);
        assert_eq!(unopened.query, "hello world\"");

        let mixed = SearchQueryMode::parse("\"first\" and \"second\"");
        assert_eq!(mixed.mode, SearchQueryMode::Semantic);
        assert_eq!(mixed.query, "\"first\" and \"second\"");
    }
}
