//! Provider-neutral WISP domain model.
//!
//! This crate defines the vocabulary shared by every other WISP crate:
//! strongly typed identifiers, the operation state machine, the normalised
//! agent event model, interactions, approvals, artefacts, tools, activity
//! entries, resources, and the typed error model.
//!
//! It deliberately depends on no UI toolkit, no async runtime, and no
//! provider SDK (`WISP-TS-ARCH-001`, tech spec §8).

pub mod activity;
pub mod approval;
pub mod artefact;
pub mod error;
pub mod event;
pub mod ids;
pub mod interaction;
pub mod operation;
pub mod provider;
pub mod resource;
pub mod session;
pub mod tool;

pub use activity::{ActivityCategory, ActivityEntry, ActivitySeverity};
pub use approval::{
    ApprovalAction, ApprovalDecision, ApprovalFingerprint, ApprovalOutcome, ApprovalRequest,
    PolicyKey, POLICY_VERSION,
};
pub use artefact::{
    ArtefactKind, ArtefactPayload, DiffPayload, FormField, FormFieldKind, FormSpec,
    FormValidationError, NotificationLevel, ProgressPayload, TablePayload, UiArtefact,
};
pub use error::{WispError, WispErrorKind};
pub use event::{AgentEvent, AgentStatus, UsageReport};
pub use ids::{
    ApprovalId, ArtefactId, InteractionId, MessageId, ModelId, OperationId, ProviderId,
    ProviderSessionRef, SessionId, ToolCallId, WorkspaceId,
};
pub use interaction::{InteractionRequest, InteractionResponse};
pub use operation::{Operation, OperationState, TransitionError};
pub use provider::{ModelDescriptor, ProviderCapabilities, ProviderIdentity, ProviderStatus};
pub use resource::{
    ResourceContent, ResourceEntry, ResourceKind, ResourcePath, ResourcePathError,
    ResourcePreview, ResourceReference,
};
pub use session::{Message, MessageCompletion, MessageRole, SessionMeta};
pub use tool::{ToolCallState, ToolError, ToolRequest, ToolResult};
