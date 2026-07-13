//! Provider-neutral agent event model (tech spec §9.4).

use serde::{Deserialize, Serialize};

use crate::activity::ActivityEntry;
use crate::approval::ApprovalRequest;
use crate::artefact::UiArtefact;
use crate::error::WispError;
use crate::ids::OperationId;
use crate::interaction::InteractionRequest;
use crate::tool::ToolRequest;

/// Generic status a provider can report for an operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentStatus {
    Working,
    WaitingForTool,
    /// Provider-side context compaction or housekeeping.
    Housekeeping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageReport {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub description: Option<String>,
}

/// Normalised events emitted by every provider adapter
/// (`WISP-TS-PROV-001`). SDK types never cross this boundary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AgentEvent {
    TextDelta {
        operation_id: OperationId,
        text: String,
    },
    MessageCompleted {
        operation_id: OperationId,
        content: String,
    },
    StatusChanged {
        operation_id: OperationId,
        status: AgentStatus,
    },
    ArtefactProduced {
        operation_id: OperationId,
        artefact: UiArtefact,
    },
    ArtefactUpdated {
        operation_id: OperationId,
        artefact: UiArtefact,
    },
    ToolRequested {
        operation_id: OperationId,
        request: ToolRequest,
    },
    ApprovalRequired {
        operation_id: OperationId,
        request: ApprovalRequest,
    },
    InteractionRequired {
        operation_id: OperationId,
        request: InteractionRequest,
    },
    UsageReported {
        operation_id: OperationId,
        usage: UsageReport,
    },
    ActivityReported {
        operation_id: OperationId,
        entry: ActivityEntry,
    },
    Completed {
        operation_id: OperationId,
    },
    Cancelled {
        operation_id: OperationId,
    },
    Failed {
        operation_id: OperationId,
        error: WispError,
    },
}

impl AgentEvent {
    #[must_use]
    pub fn operation_id(&self) -> OperationId {
        match self {
            Self::TextDelta { operation_id, .. }
            | Self::MessageCompleted { operation_id, .. }
            | Self::StatusChanged { operation_id, .. }
            | Self::ArtefactProduced { operation_id, .. }
            | Self::ArtefactUpdated { operation_id, .. }
            | Self::ToolRequested { operation_id, .. }
            | Self::ApprovalRequired { operation_id, .. }
            | Self::InteractionRequired { operation_id, .. }
            | Self::UsageReported { operation_id, .. }
            | Self::ActivityReported { operation_id, .. }
            | Self::Completed { operation_id }
            | Self::Cancelled { operation_id }
            | Self::Failed { operation_id, .. } => *operation_id,
        }
    }

    /// True for events that terminate an operation.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Completed { .. } | Self::Cancelled { .. } | Self::Failed { .. }
        )
    }
}
