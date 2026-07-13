use crate::{
    ActivityEntry, ApprovalRequest, InteractionRequest, OperationId, ToolRequest, UiArtefact,
    WispError,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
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

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum AgentStatus {
    Working,
    WaitingForApproval,
    WaitingForInput,
    WaitingForTool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct UsageReport {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub provider_reported: bool,
}
