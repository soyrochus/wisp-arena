use crate::{
    ContextReference, MessageId, ModelId, OperationId, ProviderId, SessionId, UiArtefact,
    WorkspaceId,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum MessageRole {
    User,
    Assistant,
    SystemNotice,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MessageRecord {
    pub schema_version: u32,
    pub id: MessageId,
    pub operation_id: Option<OperationId>,
    pub role: MessageRole,
    pub content: String,
    pub context: Vec<ContextReference>,
    pub incomplete: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SessionRecord {
    pub schema_version: u32,
    pub id: SessionId,
    pub workspace_id: WorkspaceId,
    pub title: String,
    pub provider: ProviderId,
    pub model: Option<ModelId>,
    pub messages: Vec<MessageRecord>,
    pub artefacts: Vec<UiArtefact>,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}
