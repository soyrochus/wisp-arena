use crate::{ApprovalId, InteractionId, ModelId, OperationId, ProviderId, SessionId};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::OffsetDateTime;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OperationRecord {
    pub schema_version: u32,
    pub id: OperationId,
    pub session_id: SessionId,
    pub provider: ProviderId,
    pub model: Option<ModelId>,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum OperationState {
    Created,
    Starting,
    Running,
    WaitingForApproval(ApprovalId),
    WaitingForInput(InteractionId),
    WaitingForTool,
    Cancelling,
    Completed,
    Cancelled,
    Failed,
}

impl OperationState {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Failed)
    }
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum TransitionError {
    #[error("operation already reached a terminal state")]
    AlreadyTerminal,
    #[error("invalid operation state transition")]
    Invalid,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Operation {
    pub schema_version: u32,
    pub id: OperationId,
    pub state: OperationState,
    pub pending_approvals: Vec<ApprovalId>,
    pub pending_interactions: Vec<InteractionId>,
}

impl Operation {
    pub fn new(id: OperationId) -> Self {
        Self {
            schema_version: crate::SCHEMA_VERSION,
            id,
            state: OperationState::Created,
            pending_approvals: vec![],
            pending_interactions: vec![],
        }
    }

    pub fn transition(&mut self, next: OperationState) -> Result<(), TransitionError> {
        if self.state.is_terminal() {
            return Err(TransitionError::AlreadyTerminal);
        }
        let valid = matches!(
            (&self.state, &next),
            (OperationState::Created, OperationState::Starting)
                | (OperationState::Created, OperationState::Cancelled)
                | (OperationState::Created, OperationState::Failed)
                | (OperationState::Starting, OperationState::Running)
                | (OperationState::Starting, OperationState::Failed)
                | (OperationState::Starting, OperationState::Cancelling)
                | (
                    OperationState::Running,
                    OperationState::WaitingForApproval(_)
                )
                | (OperationState::Running, OperationState::WaitingForInput(_))
                | (OperationState::Running, OperationState::WaitingForTool)
                | (OperationState::Running, OperationState::Completed)
                | (OperationState::Running, OperationState::Failed)
                | (OperationState::Running, OperationState::Cancelling)
                | (
                    OperationState::WaitingForApproval(_),
                    OperationState::Running
                )
                | (
                    OperationState::WaitingForApproval(_),
                    OperationState::Cancelling
                )
                | (OperationState::WaitingForInput(_), OperationState::Running)
                | (
                    OperationState::WaitingForInput(_),
                    OperationState::Cancelling
                )
                | (OperationState::WaitingForTool, OperationState::Running)
                | (OperationState::WaitingForTool, OperationState::Cancelling)
                | (OperationState::Cancelling, OperationState::Cancelled)
        );
        if !valid {
            return Err(TransitionError::Invalid);
        }
        if next.is_terminal() {
            self.pending_approvals.clear();
            self.pending_interactions.clear();
        }
        self.state = next;
        Ok(())
    }
}
