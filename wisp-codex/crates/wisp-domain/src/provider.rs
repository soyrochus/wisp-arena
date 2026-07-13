use crate::{AgentEvent, ModelId, OperationId, ProviderId, ResourcePath, SessionId, WispError};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderIdentity {
    pub id: ProviderId,
    pub display_name: String,
    pub implementation_version: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub cancellation: bool,
    pub model_discovery: bool,
    pub session_resume: bool,
    pub tool_calls: bool,
    pub structured_elicitation: bool,
    pub freeform_user_input: bool,
    pub usage_reporting: bool,
    pub image_attachments: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ProviderStatus {
    Unavailable,
    Connecting,
    Ready,
    Working,
    AuthenticationRequired,
    Error,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ModelDescriptor {
    pub id: ModelId,
    pub display_name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderSessionRef {
    pub provider: ProviderId,
    pub opaque_id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CreateProviderSession {
    pub session_id: SessionId,
    pub model: Option<ModelId>,
    pub system_instructions: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ResumeProviderSession {
    pub session_id: SessionId,
    pub continuation: ProviderSessionRef,
    pub model: Option<ModelId>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AgentRequest {
    pub session_id: SessionId,
    pub operation_id: OperationId,
    pub model: Option<ModelId>,
    pub text: String,
    pub selected_resources: Vec<ResourcePath>,
}

pub type AgentEventSink = Arc<dyn Fn(AgentEvent) + Send + Sync>;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OperationHandle {
    pub operation_id: OperationId,
}

#[async_trait]
pub trait AgentProvider: Send + Sync {
    fn identity(&self) -> ProviderIdentity;
    fn capabilities(&self) -> ProviderCapabilities;
    async fn start(&self) -> Result<(), WispError>;
    async fn status(&self) -> ProviderStatus;
    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, WispError>;
    async fn create_session(
        &self,
        request: CreateProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError>;
    async fn resume_session(
        &self,
        request: ResumeProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError>;
    async fn shutdown(&self) -> Result<(), WispError>;
}

#[async_trait]
pub trait AgentSession: Send + Sync {
    fn provider_session_ref(&self) -> ProviderSessionRef;
    async fn start_operation(
        &self,
        request: AgentRequest,
        sink: AgentEventSink,
    ) -> Result<OperationHandle, WispError>;
    async fn cancel(&self, operation_id: OperationId) -> Result<(), WispError>;
    async fn disconnect(&self) -> Result<(), WispError>;
}
