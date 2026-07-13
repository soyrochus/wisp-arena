//! Commands the UI sends to the application coordinator (tech spec §10).
//!
//! The UI never invokes services directly; every user intent becomes an
//! `AppCommand` on the bounded command channel.

use wisp_domain::{
    ApprovalDecision, ApprovalId, InteractionId, ModelId, OperationId, ProviderId,
    ResourcePath, ResourceReference, SessionId,
};

#[derive(Debug, Clone, PartialEq)]
pub enum AppCommand {
    /// Open a workspace chosen through the native directory dialog.
    OpenWorkspace,
    /// Open a specific directory (recent-workspace entry).
    OpenWorkspacePath(std::path::PathBuf),
    CloseWorkspace,
    RefreshWorkspace,
    /// Lazily list one directory of the resource tree.
    LoadDirectory(ResourcePath),
    /// Request a preview of a resource.
    PreviewResource(ResourcePath),
    /// Attach a resource to the composer context.
    SelectResource(ResourcePath),
    RemoveContextResource(ResourcePath),

    CreateSession,
    SelectSession(SessionId),
    RenameSession(SessionId, String),
    /// Delete after UI-side confirmation (`WISP-FR-SES-004`).
    DeleteSession(SessionId),

    SelectProvider(ProviderId),
    SelectModel(ModelId),
    /// Ask the active provider to (re)start and report status.
    StartProvider,

    SendMessage {
        session_id: SessionId,
        text: String,
        resources: Vec<ResourceReference>,
    },
    CancelOperation(OperationId),

    ResolveApproval {
        approval_id: ApprovalId,
        decision: ApprovalDecision,
    },
    SubmitInteraction {
        interaction_id: InteractionId,
        values: serde_json::Value,
    },
    /// Answer a question interaction.
    AnswerInteraction {
        interaction_id: InteractionId,
        answer: String,
    },
    CancelInteraction(InteractionId),

    /// Persist a settings change (theme, panel defaults, …).
    UpdateSettings(SettingsUpdate),

    ShutdownRequested,
}

/// Settings mutations the UI can request. Kept as a typed enum so the
/// coordinator can persist without interpreting UI widgets.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsUpdate {
    Theme(String),
    ResourcesPanelVisible(bool),
    ActivityPanelVisible(bool),
}
