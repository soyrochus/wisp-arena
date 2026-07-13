//! Events the application runtime publishes to the UI (tech spec §10).
//!
//! The UI renders exclusively from application state and these events
//! (`WISP-TS-ARCH-012`).

use std::path::PathBuf;

use wisp_domain::{
    ActivityEntry, AgentEvent, ApprovalRequest, InteractionRequest, Message, ModelDescriptor,
    ModelId, OperationId, OperationState, ProviderId, ProviderIdentity, ProviderStatus,
    ResourceEntry, ResourcePath, ResourcePreview, SessionId, SessionMeta, WispError,
    WorkspaceId,
};

#[derive(Debug, Clone, PartialEq)]
pub enum AppEvent {
    WorkspaceOpened {
        workspace_id: WorkspaceId,
        name: String,
        path: PathBuf,
    },
    WorkspaceClosed,
    /// A recent workspace could not be opened (missing, permission, …).
    WorkspaceUnavailable {
        path: PathBuf,
        error: WispError,
    },
    RecentWorkspaces(Vec<RecentWorkspace>),
    DirectoryLoaded {
        directory: ResourcePath,
        entries: Vec<ResourceEntry>,
    },
    /// The watcher or a manual refresh invalidated the tree.
    WorkspaceChanged,
    PreviewLoaded(ResourcePreview),
    PreviewFailed {
        path: ResourcePath,
        error: WispError,
    },
    ContextChanged(Vec<wisp_domain::ResourceReference>),

    SessionsChanged(Vec<SessionMeta>),
    SessionSelected {
        meta: SessionMeta,
        messages: Vec<Message>,
        /// Non-fatal problems found while loading (e.g. torn trailing
        /// record) — reported, never silently dropped.
        load_warnings: Vec<String>,
    },
    SessionLoadFailed {
        session_id: SessionId,
        error: WispError,
    },
    MessageAppended(Message),

    ProviderStatusChanged {
        provider: ProviderId,
        status: ProviderStatus,
    },
    ProvidersAvailable(Vec<ProviderIdentity>),
    ModelsDiscovered {
        provider: ProviderId,
        models: Vec<ModelDescriptor>,
    },
    ModelSelected(Option<ModelId>),

    OperationChanged {
        operation_id: OperationId,
        session_id: SessionId,
        state: OperationState,
    },
    /// Streaming text for the in-progress assistant message (already
    /// coalesced by the coordinator).
    AssistantDelta {
        operation_id: OperationId,
        text: String,
    },
    /// Raw normalised agent event fan-out for artefacts and requests.
    Agent(AgentEvent),
    ApprovalPending(ApprovalRequest),
    ApprovalResolved {
        approval_id: wisp_domain::ApprovalId,
        outcome: String,
    },
    InteractionPending(InteractionRequest),
    InteractionResolved {
        interaction_id: wisp_domain::InteractionId,
    },

    Activity(ActivityEntry),
    PersistenceError(WispError),
    SettingsChanged(SettingsSnapshot),

    /// Shutdown sequencing (tech spec §25.5).
    ShutdownBlockedByActiveOperation {
        operation_id: OperationId,
    },
    ShutdownReady,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecentWorkspace {
    pub path: PathBuf,
    pub name: String,
    pub available: bool,
}

/// Read-only projection of persisted settings for the UI.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsSnapshot {
    pub theme: String,
    pub resources_panel_visible: bool,
    pub activity_panel_visible: bool,
    pub provider: Option<ProviderId>,
    pub model: Option<ModelId>,
}
