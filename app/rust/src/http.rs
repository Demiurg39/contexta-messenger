//! Typed HTTP REST client connecting `app/rust` to `contexta-server` over `rustls`.

use std::sync::Arc;

use contexta_common::{
    AuthResultDto, ChatCatchupDto, ChatInfoDto, ChatKind, ChatSummary, ContactDto, ContextaError,
    FraudAlertDto, MemoryItemDto, MemoryKind, MemoryVisibility, MessageDto, SearchResponseDto,
    ThreadDto, TwinFeedbackOutcome, TwinMode, TwinSettingsDto, UserGender, UserProfile,
};
use reqwest::header::AUTHORIZATION;
use reqwest::multipart::{Form, Part};
use reqwest::{Method, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use crate::runtime::ClientContext;

#[derive(Debug, Deserialize)]
struct VerifyOtpWireResponse {
    token: String,
    is_new_user: bool,
    profile: UserProfile,
}

#[derive(Debug, Serialize)]
struct RequestOtpBody<'a> {
    phone: &'a str,
}

#[derive(Debug, Serialize)]
struct VerifyOtpBody<'a> {
    phone: &'a str,
    code: &'a str,
}

#[derive(Debug, Serialize)]
struct CompleteProfileBody {
    first_name: String,
    last_name: Option<String>,
    username: Option<String>,
    avatar_url: Option<String>,
    bio: Option<String>,
    birthday: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gender: Option<UserGender>,
}

#[derive(Debug, Serialize)]
struct UpdateProfileBody {
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
    avatar_url: Option<String>,
    bio: Option<String>,
    birthday: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gender: Option<UserGender>,
}

#[derive(Debug, Serialize)]
struct CreateChatBody {
    kind: ChatKind,
    member_ids: Vec<Uuid>,
    title: Option<String>,
    description: Option<String>,
}

#[derive(Debug, Serialize)]
struct BulkTwinBody {
    chat_ids: Vec<Uuid>,
    enabled: bool,
}

#[derive(Debug, Serialize)]
struct AddContactBody {
    contact_user_id: Uuid,
    nickname: Option<String>,
}

#[derive(Debug, Serialize)]
struct SendMessageBody {
    text: String,
    reply_to_id: Option<Uuid>,
    thread_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
struct EditMessageBody {
    text: String,
}

#[derive(Debug, Serialize)]
struct UpdateMessageThreadBody {
    thread_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
struct CreateMemoryBody {
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<MemoryKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_message_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    visibility: Option<MemoryVisibility>,
}

#[derive(Debug, Serialize)]
struct ToggleMemoryBody {
    is_done: bool,
}

#[derive(Debug, Serialize)]
struct UpdateTwinBody {
    enabled: bool,
    mode: TwinMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    ghost_text_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auto_reply_when_offline: Option<bool>,
    persona_prompt: String,
    active_from: Option<String>,
    active_until: Option<String>,
    auto_reply_delay_secs: u32,
}

#[derive(Debug, Serialize)]
struct TwinFeedbackBody {
    chat_id: Uuid,
    suggested_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    actual_text: Option<String>,
    outcome: TwinFeedbackOutcome,
}

#[derive(Debug, Serialize)]
struct SuggestTwinBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    draft_prefix: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SuggestTwinWireResponse {
    suggestion: Option<String>,
}

#[derive(Debug, Serialize)]
struct RegisterDeviceBody {
    platform: String,
    token: String,
}

/// Parameters for a multipart attachment/voice upload.
#[derive(Debug, Clone)]
pub struct AttachmentUpload {
    pub chat_id: Uuid,
    pub bytes: Vec<u8>,
    pub file_name: String,
    pub mime_type: String,
    pub kind: Option<String>,
    pub duration_ms: Option<u32>,
    pub caption: Option<String>,
    pub reply_to_id: Option<Uuid>,
    pub thread_id: Option<Uuid>,
}

/// Builds an endpoint [`Url`] from a base server URL, relative API path, and query parameters.
pub fn build_url(base: &Url, path: &str, query: &[(&str, String)]) -> Result<Url, ContextaError> {
    let clean_path = path.trim_start_matches('/');
    let mut base_str = base.as_str().trim_end_matches('/').to_owned();
    base_str.push('/');
    base_str.push_str(clean_path);

    let mut url = Url::parse(&base_str)
        .map_err(|err| ContextaError::Validation(format!("invalid endpoint URL: {err}")))?;

    if !query.is_empty() {
        let mut pairs = url.query_pairs_mut();
        for (k, v) in query {
            pairs.append_pair(k, v);
        }
    }

    Ok(url)
}

/// Maps a non-2xx HTTP status code and optional response body into a [`ContextaError`].
pub fn map_http_error(status: StatusCode, body: &[u8]) -> ContextaError {
    if let Ok(parsed) = serde_json::from_slice::<ContextaError>(body) {
        return parsed;
    }

    let detail = String::from_utf8_lossy(body).trim().to_owned();
    let msg = if detail.is_empty() {
        status
            .canonical_reason()
            .unwrap_or("request failed")
            .to_owned()
    } else {
        detail
    };

    match status {
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => {
            ContextaError::Validation(msg)
        }
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ContextaError::Unauthorized(msg),
        StatusCode::NOT_FOUND => ContextaError::NotFound(msg),
        StatusCode::CONFLICT => ContextaError::Conflict(msg),
        StatusCode::TOO_MANY_REQUESTS => ContextaError::RateLimited(msg),
        StatusCode::BAD_GATEWAY | StatusCode::SERVICE_UNAVAILABLE | StatusCode::GATEWAY_TIMEOUT => {
            ContextaError::Network(msg)
        }
        _ => ContextaError::Internal(format!("HTTP {}: {msg}", status.as_u16())),
    }
}

/// Typed REST API client bound to a [`ClientContext`].
#[derive(Clone)]
pub struct ApiClient {
    ctx: Arc<ClientContext>,
}

impl ApiClient {
    /// Creates a new [`ApiClient`] using the given [`ClientContext`].
    pub fn new(ctx: Arc<ClientContext>) -> Self {
        Self { ctx }
    }

    async fn build_request(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<reqwest::RequestBuilder, ContextaError> {
        let url = build_url(&self.ctx.base_url, path, query)?;
        let mut req = self.ctx.http.request(method, url);
        if let Some(token) = self.ctx.auth_token().await {
            req = req.header(AUTHORIZATION, format!("Bearer {token}"));
        }
        Ok(req)
    }

    async fn send_and_check(
        &self,
        req: reqwest::RequestBuilder,
    ) -> Result<Response, ContextaError> {
        let resp = req
            .send()
            .await
            .map_err(|err| ContextaError::Network(err.to_string()))?;
        let status = resp.status();
        if status.is_success() {
            Ok(resp)
        } else {
            let body = resp.bytes().await.unwrap_or_default();
            Err(map_http_error(status, &body))
        }
    }

    async fn send_json<T: DeserializeOwned>(
        &self,
        req: reqwest::RequestBuilder,
    ) -> Result<T, ContextaError> {
        let resp = self.send_and_check(req).await?;
        resp.json::<T>()
            .await
            .map_err(|err| ContextaError::Internal(format!("invalid JSON response: {err}")))
    }

    // -------------------------------------------------------------------------
    // Auth & Users
    // -------------------------------------------------------------------------

    /// `POST /api/v1/auth/request-otp`
    pub async fn request_otp(&self, phone: &str) -> Result<(), ContextaError> {
        let req = self
            .build_request(Method::POST, "/api/v1/auth/request-otp", &[])
            .await?
            .json(&RequestOtpBody { phone });
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `POST /api/v1/auth/verify-otp`
    pub async fn verify_otp(
        &self,
        phone: &str,
        code: &str,
    ) -> Result<AuthResultDto, ContextaError> {
        let req = self
            .build_request(Method::POST, "/api/v1/auth/verify-otp", &[])
            .await?
            .json(&VerifyOtpBody { phone, code });
        let wire: VerifyOtpWireResponse = self.send_json(req).await?;
        Ok(AuthResultDto {
            access_token: wire.token,
            is_new_user: wire.is_new_user,
            user: wire.profile,
        })
    }

    /// `POST /api/v1/auth/complete-profile`
    #[allow(clippy::too_many_arguments)]
    pub async fn complete_profile(
        &self,
        first_name: String,
        last_name: Option<String>,
        username: Option<String>,
        bio: Option<String>,
        birthday: Option<String>,
        avatar_url: Option<String>,
        gender: Option<UserGender>,
    ) -> Result<UserProfile, ContextaError> {
        let req = self
            .build_request(Method::POST, "/api/v1/auth/complete-profile", &[])
            .await?
            .json(&CompleteProfileBody {
                first_name,
                last_name,
                username,
                avatar_url,
                bio,
                birthday,
                gender,
            });
        self.send_json(req).await
    }

    /// `GET /api/v1/users/me`
    pub async fn get_me(&self) -> Result<UserProfile, ContextaError> {
        let req = self
            .build_request(Method::GET, "/api/v1/users/me", &[])
            .await?;
        self.send_json(req).await
    }

    /// `PATCH /api/v1/users/me`
    #[allow(clippy::too_many_arguments)]
    pub async fn update_profile(
        &self,
        first_name: Option<String>,
        last_name: Option<String>,
        username: Option<String>,
        bio: Option<String>,
        birthday: Option<String>,
        avatar_url: Option<String>,
        gender: Option<UserGender>,
    ) -> Result<UserProfile, ContextaError> {
        let req = self
            .build_request(Method::PATCH, "/api/v1/users/me", &[])
            .await?
            .json(&UpdateProfileBody {
                first_name,
                last_name,
                username,
                avatar_url,
                bio,
                birthday,
                gender,
            });
        self.send_json(req).await
    }

    /// `GET /api/v1/users/lookup?q=...`
    pub async fn lookup_user(&self, query: &str) -> Result<UserProfile, ContextaError> {
        let req = self
            .build_request(
                Method::GET,
                "/api/v1/users/lookup",
                &[("q", query.to_owned())],
            )
            .await?;
        self.send_json(req).await
    }

    /// `POST /api/v1/users/{id}/block`
    pub async fn block_user(&self, user_id: Uuid) -> Result<(), ContextaError> {
        let req = self
            .build_request(Method::POST, &format!("/api/v1/users/{user_id}/block"), &[])
            .await?;
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `DELETE /api/v1/users/{id}/block`
    pub async fn unblock_user(&self, user_id: Uuid) -> Result<(), ContextaError> {
        let req = self
            .build_request(
                Method::DELETE,
                &format!("/api/v1/users/{user_id}/block"),
                &[],
            )
            .await?;
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Chats & Contacts
    // -------------------------------------------------------------------------

    /// `GET /api/v1/chats`
    pub async fn get_chats(&self) -> Result<Vec<ChatSummary>, ContextaError> {
        let req = self
            .build_request(Method::GET, "/api/v1/chats", &[])
            .await?;
        self.send_json(req).await
    }

    /// `POST /api/v1/chats`
    pub async fn create_chat(
        &self,
        kind: ChatKind,
        member_ids: Vec<Uuid>,
        title: Option<String>,
        description: Option<String>,
    ) -> Result<ChatSummary, ContextaError> {
        let req = self
            .build_request(Method::POST, "/api/v1/chats", &[])
            .await?
            .json(&CreateChatBody {
                kind,
                member_ids,
                title,
                description,
            });
        self.send_json(req).await
    }

    /// `GET /api/v1/chats/{id}/info`
    pub async fn get_chat_info(&self, chat_id: Uuid) -> Result<ChatInfoDto, ContextaError> {
        let req = self
            .build_request(Method::GET, &format!("/api/v1/chats/{chat_id}/info"), &[])
            .await?;
        self.send_json(req).await
    }

    /// `POST /api/v1/chats/twin`
    pub async fn set_twin_for_chats(
        &self,
        chat_ids: Vec<Uuid>,
        enabled: bool,
    ) -> Result<(), ContextaError> {
        let req = self
            .build_request(Method::POST, "/api/v1/chats/twin", &[])
            .await?
            .json(&BulkTwinBody { chat_ids, enabled });
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `DELETE /api/v1/chats/{id}/history`
    pub async fn clear_chat_history(&self, chat_id: Uuid) -> Result<(), ContextaError> {
        let req = self
            .build_request(
                Method::DELETE,
                &format!("/api/v1/chats/{chat_id}/history"),
                &[],
            )
            .await?;
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `DELETE /api/v1/chats/{id}`
    pub async fn delete_chat(&self, chat_id: Uuid) -> Result<(), ContextaError> {
        let req = self
            .build_request(Method::DELETE, &format!("/api/v1/chats/{chat_id}"), &[])
            .await?;
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `GET /api/v1/chats/{id}/threads`
    pub async fn get_chat_threads(&self, chat_id: Uuid) -> Result<Vec<ThreadDto>, ContextaError> {
        let req = self
            .build_request(
                Method::GET,
                &format!("/api/v1/chats/{chat_id}/threads"),
                &[],
            )
            .await?;
        self.send_json(req).await
    }

    /// `POST /api/v1/chats/{id}/catchup`
    pub async fn get_chat_catchup(&self, chat_id: Uuid) -> Result<ChatCatchupDto, ContextaError> {
        let req = self
            .build_request(
                Method::POST,
                &format!("/api/v1/chats/{chat_id}/catchup"),
                &[],
            )
            .await?;
        self.send_json(req).await
    }

    /// `POST /api/v1/chats/{id}/handoff/dismiss`
    pub async fn dismiss_chat_handoff(&self, chat_id: Uuid) -> Result<(), ContextaError> {
        let req = self
            .build_request(
                Method::POST,
                &format!("/api/v1/chats/{chat_id}/handoff/dismiss"),
                &[],
            )
            .await?;
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `GET /api/v1/contacts`
    pub async fn get_contacts(&self) -> Result<Vec<ContactDto>, ContextaError> {
        let req = self
            .build_request(Method::GET, "/api/v1/contacts", &[])
            .await?;
        self.send_json(req).await
    }

    /// `POST /api/v1/contacts`
    pub async fn add_contact(
        &self,
        contact_user_id: Uuid,
        nickname: Option<String>,
    ) -> Result<(), ContextaError> {
        let req = self
            .build_request(Method::POST, "/api/v1/contacts", &[])
            .await?
            .json(&AddContactBody {
                contact_user_id,
                nickname,
            });
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `GET /api/v1/chats/{id}/fraud-alerts` or `GET /api/v1/fraud-alerts`
    pub async fn get_fraud_alerts(
        &self,
        chat_id: Option<Uuid>,
    ) -> Result<Vec<FraudAlertDto>, ContextaError> {
        let path = match chat_id {
            Some(cid) => format!("/api/v1/chats/{cid}/fraud-alerts"),
            None => "/api/v1/fraud-alerts".to_owned(),
        };
        let req = self.build_request(Method::GET, &path, &[]).await?;
        self.send_json(req).await
    }

    /// `POST /api/v1/fraud-alerts/{id}/dismiss`
    pub async fn dismiss_fraud_alert(&self, alert_id: Uuid) -> Result<(), ContextaError> {
        let req = self
            .build_request(
                Method::POST,
                &format!("/api/v1/fraud-alerts/{alert_id}/dismiss"),
                &[],
            )
            .await?;
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Messages & Attachments
    // -------------------------------------------------------------------------

    /// `GET /api/v1/chats/{id}/messages`
    pub async fn get_messages(
        &self,
        chat_id: Uuid,
        thread_id: Option<Uuid>,
        before_id: Option<Uuid>,
        limit: u32,
    ) -> Result<Vec<MessageDto>, ContextaError> {
        let mut query = vec![("limit", limit.to_string())];
        if let Some(tid) = thread_id {
            query.push(("thread_id", tid.to_string()));
        }
        if let Some(bid) = before_id {
            query.push(("before_id", bid.to_string()));
        }
        let req = self
            .build_request(
                Method::GET,
                &format!("/api/v1/chats/{chat_id}/messages"),
                &query,
            )
            .await?;
        self.send_json(req).await
    }

    /// `POST /api/v1/chats/{id}/messages`
    pub async fn send_message(
        &self,
        chat_id: Uuid,
        text: String,
        reply_to_id: Option<Uuid>,
        thread_id: Option<Uuid>,
    ) -> Result<MessageDto, ContextaError> {
        let req = self
            .build_request(
                Method::POST,
                &format!("/api/v1/chats/{chat_id}/messages"),
                &[],
            )
            .await?
            .json(&SendMessageBody {
                text,
                reply_to_id,
                thread_id,
            });
        self.send_json(req).await
    }

    /// `POST /api/v1/chats/{id}/attachments` (multipart upload for voice notes and files).
    pub async fn upload_attachment(
        &self,
        upload: AttachmentUpload,
    ) -> Result<MessageDto, ContextaError> {
        let file_part = Part::bytes(upload.bytes)
            .file_name(upload.file_name)
            .mime_str(&upload.mime_type)
            .map_err(|err| ContextaError::Validation(format!("invalid mime_type: {err}")))?;

        let mut form = Form::new().part("file", file_part);
        if let Some(kind) = upload.kind {
            form = form.text("kind", kind);
        }
        if let Some(duration) = upload.duration_ms {
            form = form.text("duration_ms", duration.to_string());
        }
        if let Some(caption) = upload.caption {
            form = form.text("text", caption);
        }
        if let Some(reply_id) = upload.reply_to_id {
            form = form.text("reply_to_id", reply_id.to_string());
        }
        if let Some(tid) = upload.thread_id {
            form = form.text("thread_id", tid.to_string());
        }

        let req = self
            .build_request(
                Method::POST,
                &format!("/api/v1/chats/{}/attachments", upload.chat_id),
                &[],
            )
            .await?
            .multipart(form);
        self.send_json(req).await
    }

    /// `GET /api/v1/attachments/{id}`
    pub async fn download_attachment(&self, attachment_id: Uuid) -> Result<Vec<u8>, ContextaError> {
        let req = self
            .build_request(
                Method::GET,
                &format!("/api/v1/attachments/{attachment_id}"),
                &[],
            )
            .await?;
        let resp = self.send_and_check(req).await?;
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|err| ContextaError::Network(err.to_string()))
    }

    /// `POST /api/v1/messages/{id}/transcribe`
    pub async fn transcribe_message(&self, message_id: Uuid) -> Result<MessageDto, ContextaError> {
        let req = self
            .build_request(
                Method::POST,
                &format!("/api/v1/messages/{message_id}/transcribe"),
                &[],
            )
            .await?;
        self.send_json(req).await
    }

    /// `PATCH /api/v1/messages/{id}`
    pub async fn edit_message(
        &self,
        message_id: Uuid,
        text: String,
    ) -> Result<MessageDto, ContextaError> {
        let req = self
            .build_request(
                Method::PATCH,
                &format!("/api/v1/messages/{message_id}"),
                &[],
            )
            .await?
            .json(&EditMessageBody { text });
        self.send_json(req).await
    }

    /// `DELETE /api/v1/messages/{id}`
    pub async fn delete_message(&self, message_id: Uuid) -> Result<(), ContextaError> {
        let req = self
            .build_request(
                Method::DELETE,
                &format!("/api/v1/messages/{message_id}"),
                &[],
            )
            .await?;
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `PATCH /api/v1/messages/{id}/thread`
    pub async fn set_message_thread(
        &self,
        message_id: Uuid,
        thread_id: Option<Uuid>,
    ) -> Result<MessageDto, ContextaError> {
        let req = self
            .build_request(
                Method::PATCH,
                &format!("/api/v1/messages/{message_id}/thread"),
                &[],
            )
            .await?
            .json(&UpdateMessageThreadBody { thread_id });
        self.send_json(req).await
    }

    // -------------------------------------------------------------------------
    // Search & Memories
    // -------------------------------------------------------------------------

    /// `POST /api/v1/chats/{id}/memories`
    pub async fn create_memory(
        &self,
        chat_id: Uuid,
        content: String,
        kind: Option<MemoryKind>,
        source_message_id: Option<Uuid>,
        visibility: Option<MemoryVisibility>,
    ) -> Result<MemoryItemDto, ContextaError> {
        let req = self
            .build_request(
                Method::POST,
                &format!("/api/v1/chats/{chat_id}/memories"),
                &[],
            )
            .await?
            .json(&CreateMemoryBody {
                content,
                kind,
                source_message_id,
                visibility,
            });
        self.send_json(req).await
    }

    /// `DELETE /api/v1/memories/{id}`
    pub async fn delete_memory(&self, memory_id: Uuid) -> Result<(), ContextaError> {
        let req = self
            .build_request(
                Method::DELETE,
                &format!("/api/v1/memories/{memory_id}"),
                &[],
            )
            .await?;
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `GET /api/v1/search?q=...&chat_id=...`
    pub async fn search(
        &self,
        query_text: &str,
        chat_id: Option<Uuid>,
    ) -> Result<SearchResponseDto, ContextaError> {
        let mut query = vec![("q", query_text.to_owned())];
        if let Some(cid) = chat_id {
            query.push(("chat_id", cid.to_string()));
        }
        let req = self
            .build_request(Method::GET, "/api/v1/search", &query)
            .await?;
        self.send_json(req).await
    }

    /// `PATCH /api/v1/memories/{id}`
    pub async fn toggle_memory_done(
        &self,
        memory_id: Uuid,
        is_done: bool,
    ) -> Result<MemoryItemDto, ContextaError> {
        let req = self
            .build_request(Method::PATCH, &format!("/api/v1/memories/{memory_id}"), &[])
            .await?
            .json(&ToggleMemoryBody { is_done });
        self.send_json(req).await
    }

    // -------------------------------------------------------------------------
    // Twin Settings & Devices
    // -------------------------------------------------------------------------

    /// `GET /api/v1/twin/settings`
    pub async fn get_twin_settings(&self) -> Result<TwinSettingsDto, ContextaError> {
        let req = self
            .build_request(Method::GET, "/api/v1/twin/settings", &[])
            .await?;
        self.send_json(req).await
    }

    /// `PUT /api/v1/twin/settings`
    #[allow(clippy::too_many_arguments)]
    pub async fn update_twin_settings(
        &self,
        enabled: bool,
        mode: TwinMode,
        ghost_text_enabled: Option<bool>,
        auto_reply_when_offline: Option<bool>,
        persona_prompt: String,
        active_from: Option<String>,
        active_until: Option<String>,
        auto_reply_delay_secs: u32,
    ) -> Result<TwinSettingsDto, ContextaError> {
        let req = self
            .build_request(Method::PUT, "/api/v1/twin/settings", &[])
            .await?
            .json(&UpdateTwinBody {
                enabled,
                mode,
                ghost_text_enabled,
                auto_reply_when_offline,
                persona_prompt,
                active_from,
                active_until,
                auto_reply_delay_secs,
            });
        self.send_json(req).await
    }

    /// `POST /api/v1/twin/feedback`
    pub async fn submit_twin_feedback(
        &self,
        chat_id: Uuid,
        suggested_text: String,
        actual_text: Option<String>,
        outcome: TwinFeedbackOutcome,
    ) -> Result<(), ContextaError> {
        let req = self
            .build_request(Method::POST, "/api/v1/twin/feedback", &[])
            .await?
            .json(&TwinFeedbackBody {
                chat_id,
                suggested_text,
                actual_text,
                outcome,
            });
        let _ = self.send_and_check(req).await?;
        Ok(())
    }

    /// `POST /api/v1/chats/{id}/twin/suggest`
    pub async fn request_twin_suggestion(
        &self,
        chat_id: Uuid,
        draft_prefix: Option<String>,
    ) -> Result<Option<String>, ContextaError> {
        let req = self
            .build_request(
                Method::POST,
                &format!("/api/v1/chats/{chat_id}/twin/suggest"),
                &[],
            )
            .await?
            .json(&SuggestTwinBody { draft_prefix });
        let wire: SuggestTwinWireResponse = self.send_json(req).await?;
        Ok(wire
            .suggestion
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()))
    }

    /// `POST /api/v1/devices`
    pub async fn register_device(
        &self,
        platform: String,
        token: String,
    ) -> Result<(), ContextaError> {
        let req = self
            .build_request(Method::POST, "/api/v1/devices", &[])
            .await?
            .json(&RegisterDeviceBody { platform, token });
        let _ = self.send_and_check(req).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use axum::extract::Multipart;
    use axum::http::HeaderMap;
    use axum::routing::{get, post};
    use axum::{Json, Router};
    use chrono::Utc;
    use contexta_common::{AttachmentDto, DeliveryStatus, MessageKind};
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn build_url_joins_paths_and_encodes_query_params() {
        let base = Url::parse("https://api.contexta.app/").unwrap();
        let u = build_url(
            &base,
            "/api/v1/search",
            &[("q", "\"hello world\"".to_owned())],
        )
        .expect("build url");
        assert_eq!(
            u.as_str(),
            "https://api.contexta.app/api/v1/search?q=%22hello+world%22"
        );
    }

    #[test]
    fn map_http_error_decodes_contexta_error_json_and_falls_back_to_status() {
        let json_body = serde_json::to_vec(&ContextaError::Conflict("username taken".to_owned()))
            .expect("serialize error");
        assert_eq!(
            map_http_error(StatusCode::CONFLICT, &json_body),
            ContextaError::Conflict("username taken".to_owned())
        );

        assert_eq!(
            map_http_error(StatusCode::BAD_REQUEST, b"bad field"),
            ContextaError::Validation("bad field".to_owned())
        );
        assert_eq!(
            map_http_error(StatusCode::UNAUTHORIZED, b"expired"),
            ContextaError::Unauthorized("expired".to_owned())
        );
        assert_eq!(
            map_http_error(StatusCode::NOT_FOUND, b"missing"),
            ContextaError::NotFound("missing".to_owned())
        );
        assert_eq!(
            map_http_error(StatusCode::TOO_MANY_REQUESTS, b"slow down"),
            ContextaError::RateLimited("slow down".to_owned())
        );
        assert_eq!(
            map_http_error(StatusCode::SERVICE_UNAVAILABLE, b"down"),
            ContextaError::Network("down".to_owned())
        );
        assert!(matches!(
            map_http_error(StatusCode::INTERNAL_SERVER_ERROR, b"oops"),
            ContextaError::Internal(_)
        ));
    }

    #[tokio::test]
    async fn api_client_injects_bearer_header_maps_errors_and_uploads_multipart() {
        let expected_chat_id = Uuid::new_v4();

        let app = Router::new()
            .route(
                "/api/v1/users/me",
                get(|headers: HeaderMap| async move {
                    let auth = headers
                        .get(AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default();
                    if auth != "Bearer test-jwt" {
                        return (
                            StatusCode::UNAUTHORIZED,
                            Json(
                                serde_json::to_value(ContextaError::Unauthorized(
                                    "missing token".to_owned(),
                                ))
                                .unwrap(),
                            ),
                        );
                    }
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
                        last_seen_at: Some(Utc::now()),
                    };
                    (StatusCode::OK, Json(serde_json::to_value(profile).unwrap()))
                }),
            )
            .route(
                "/api/v1/chats/{id}/attachments",
                post(move |mut mp: Multipart| async move {
                    let mut saw_voice = false;
                    let mut byte_len = 0usize;
                    while let Some(field) = mp.next_field().await.unwrap() {
                        match field.name() {
                            Some("kind") => {
                                saw_voice = field.text().await.unwrap() == "voice";
                            }
                            Some("file") => {
                                byte_len = field.bytes().await.unwrap().len();
                            }
                            _ => {}
                        }
                    }
                    assert!(saw_voice);
                    assert_eq!(byte_len, 5);
                    let msg = MessageDto {
                        id: Uuid::new_v4(),
                        chat_id: expected_chat_id,
                        sender_id: Uuid::new_v4(),
                        thread_id: None,
                        reply_to_id: None,
                        kind: MessageKind::Voice,
                        text: None,
                        transcript: None,
                        sent_by_twin: false,
                        delivery_status: DeliveryStatus::Sent,
                        attachment: Some(AttachmentDto {
                            url: "/api/v1/attachments/1".to_owned(),
                            mime_type: "audio/ogg".to_owned(),
                            file_name: Some("voice.ogg".to_owned()),
                            size_bytes: byte_len as u64,
                            duration_ms: Some(3000),
                        }),
                        created_at: Utc::now(),
                        edited_at: None,
                    };
                    (StatusCode::CREATED, Json(msg))
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let ctx = Arc::new(
            ClientContext::new(&format!("http://{addr}"), ":memory:", None)
                .await
                .unwrap(),
        );
        let client = ApiClient::new(Arc::clone(&ctx));

        // Without token -> 401 mapped to ContextaError::Unauthorized
        assert_eq!(
            client.get_me().await,
            Err(ContextaError::Unauthorized("missing token".to_owned()))
        );

        // With token -> 200 OK
        ctx.set_auth_token(Some("test-jwt".to_owned())).await;
        let me = client.get_me().await.expect("authorized get_me");
        assert_eq!(me.username.as_deref(), Some("alice"));

        // Multipart voice upload
        let msg = client
            .upload_attachment(AttachmentUpload {
                chat_id: expected_chat_id,
                bytes: vec![1, 2, 3, 4, 5],
                file_name: "voice.ogg".to_owned(),
                mime_type: "audio/ogg".to_owned(),
                kind: Some("voice".to_owned()),
                duration_ms: Some(3000),
                caption: None,
                reply_to_id: None,
                thread_id: None,
            })
            .await
            .expect("upload voice");
        assert_eq!(msg.kind, MessageKind::Voice);
        assert_eq!(msg.attachment.unwrap().size_bytes, 5);

        server.abort();
    }
}
