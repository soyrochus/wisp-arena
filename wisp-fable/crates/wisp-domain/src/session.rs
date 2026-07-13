//! WISP-owned session and message model (tech spec §18.2,
//! `WISP-FR-SES-*`).
//!
//! WISP session history is canonical (`WISP-TS-ARCH-010`); provider
//! continuation data is optional and its loss never erases history.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::ids::{
    MessageId, ModelId, OperationId, ProviderId, ProviderSessionRef, SessionId, WorkspaceId,
};
use crate::operation::OperationState;
use crate::resource::ResourceReference;

/// Session metadata (`session.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionMeta {
    pub id: SessionId,
    pub workspace_id: WorkspaceId,
    /// Last known workspace path, for display and recovery only.
    pub workspace_path: String,
    pub title: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    pub provider: Option<ProviderId>,
    pub model: Option<ModelId>,
    pub last_operation_state: Option<OperationState>,
    pub provider_session: Option<ProviderSessionRef>,
    /// Explicitly selected context resources.
    pub selected_resources: Vec<ResourceReference>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MessageRole {
    User,
    Assistant,
    /// System-visible notices recorded in history (e.g. structured denials).
    Notice,
}

/// Completion state of an assistant message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MessageCompletion {
    Complete,
    /// Streaming ended early; partial output stays visible, marked
    /// incomplete (`WISP-FR-CHAT-008`).
    Incomplete,
}

/// One user-visible message (`messages.jsonl` record).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub id: MessageId,
    pub session_id: SessionId,
    /// Operation this message belongs to, when provider-related.
    pub operation_id: Option<OperationId>,
    pub role: MessageRole,
    pub content: String,
    pub completion: MessageCompletion,
    /// Context attached at submission (`WISP-FR-CTX-005`).
    pub context: Vec<ResourceReference>,
    /// Provider and model that produced this message, when applicable
    /// (`WISP-FR-SES-009`).
    pub provider: Option<ProviderId>,
    pub model: Option<ModelId>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

impl Message {
    #[must_use]
    pub fn user(session_id: SessionId, content: impl Into<String>) -> Self {
        Self {
            id: MessageId::new(),
            session_id,
            operation_id: None,
            role: MessageRole::User,
            content: content.into(),
            completion: MessageCompletion::Complete,
            context: Vec::new(),
            provider: None,
            model: None,
            created_at: OffsetDateTime::now_utc(),
        }
    }
}
