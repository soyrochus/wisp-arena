//! Provider-neutral provider contracts (tech spec §12).
//!
//! Adapters emit only normalised [`AgentEvent`]s through the sink
//! (`WISP-TS-PROV-001`) and map errors to typed [`WispError`]s
//! (`WISP-TS-PROV-002`).

use wisp_domain::{
    AgentEvent, ApprovalId, ApprovalOutcome, InteractionId, InteractionResponse,
    ModelDescriptor, ModelId, OperationId, ProviderCapabilities, ProviderIdentity,
    ProviderSessionRef, ProviderStatus, ResourceReference, SessionId, ToolCallId, ToolResult,
    WispError,
};

/// Sink through which a provider adapter delivers normalised events.
///
/// Bounded: a slow consumer applies backpressure to the adapter instead of
/// growing memory without limit (`WISP-TS-ARCH-013`).
pub type AgentEventSink = tokio::sync::mpsc::Sender<AgentEvent>;

/// A request to start one agent operation.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentRequest {
    pub operation_id: OperationId,
    pub session_id: SessionId,
    pub text: String,
    pub context: Vec<ResourceReference>,
    pub model: Option<ModelId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreateProviderSession {
    pub session_id: SessionId,
    pub model: Option<ModelId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResumeProviderSession {
    pub session_id: SessionId,
    pub provider_session: ProviderSessionRef,
    pub model: Option<ModelId>,
}

/// Handle returned when an operation starts.
#[derive(Debug, Clone, PartialEq)]
pub struct OperationHandle {
    pub operation_id: OperationId,
}

/// Provider lifecycle contract (tech spec §12).
#[async_trait::async_trait]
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

/// One provider session bound to a WISP session.
#[async_trait::async_trait]
pub trait AgentSession: Send + Sync {
    fn provider_session_ref(&self) -> ProviderSessionRef;

    async fn start_operation(
        &self,
        request: AgentRequest,
        sink: AgentEventSink,
    ) -> Result<OperationHandle, WispError>;

    async fn cancel(&self, operation_id: OperationId) -> Result<(), WispError>;

    /// Deliver the outcome of an approval the session requested through
    /// `AgentEvent::ApprovalRequired`. Outcomes for unknown or stale
    /// approvals are ignored (`WISP-TS-APP-001`).
    async fn respond_approval(
        &self,
        approval_id: ApprovalId,
        outcome: ApprovalOutcome,
    ) -> Result<(), WispError>;

    /// Deliver the user's resolution of an interaction requested through
    /// `AgentEvent::InteractionRequired`.
    async fn respond_interaction(
        &self,
        interaction_id: InteractionId,
        response: InteractionResponse,
    ) -> Result<(), WispError>;

    /// Deliver the structured result of a tool call requested through
    /// `AgentEvent::ToolRequested`.
    async fn respond_tool(
        &self,
        call_id: ToolCallId,
        result: ToolResult,
    ) -> Result<(), WispError>;

    async fn disconnect(&self) -> Result<(), WispError>;
}
