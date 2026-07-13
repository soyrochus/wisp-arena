use serde::{Deserialize, Serialize};
use wisp_domain::{
    ApprovalDecision, ApprovalId, InteractionId, ModelId, OperationId, ProviderId, ResourcePath,
    SessionId,
};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum AppCommand {
    OpenWorkspace,
    OpenWorkspacePath(String),
    CloseWorkspace,
    RefreshWorkspace,
    ExpandResource(Option<ResourcePath>),
    FilterResources(String),
    PreviewResource(ResourcePath),
    SelectResource(ResourcePath),
    RemoveContextResource(ResourcePath),
    CreateSession,
    SelectSession(SessionId),
    RenameSession(SessionId, String),
    DeleteSession(SessionId),
    ConfirmDeleteSession(SessionId),
    SelectProvider(ProviderId),
    SelectModel(ModelId),
    SendMessage {
        session_id: SessionId,
        text: String,
        resources: Vec<ResourcePath>,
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
    CancelInteraction(InteractionId),
    ToggleResourcesPanel,
    ToggleActivityPanel,
    ToggleTheme,
    ClearActivity,
    ClearSession(SessionId),
    ShutdownRequested,
}

impl AppCommand {
    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::SendMessage { text, .. } if text.trim().is_empty() => {
                Err("message cannot be empty")
            }
            Self::RenameSession(_, title) if title.trim().is_empty() => {
                Err("session title cannot be empty")
            }
            _ => Ok(()),
        }
    }
}
