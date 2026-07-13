use crate::{OperationId, ResourcePath, ToolCallId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ToolKind {
    ListResources,
    ReadResource,
    SearchResources,
    ProposeWrite,
    ApplyApprovedWrite,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ToolRequest {
    pub schema_version: u32,
    pub id: ToolCallId,
    pub operation_id: OperationId,
    pub kind: ToolKind,
    pub arguments: serde_json::Value,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ToolState {
    Requested,
    Validating,
    WaitingForApproval,
    Executing,
    Completed,
    Denied,
    Cancelled,
    Failed,
}
impl ToolState {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Denied | Self::Cancelled | Self::Failed
        )
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ToolCall {
    pub request: ToolRequest,
    pub state: ToolState,
    pub result: Option<ToolResult>,
}

impl ToolCall {
    pub fn transition(&mut self, next: ToolState) -> Result<(), &'static str> {
        if self.state.is_terminal() {
            return Err("tool call already terminal");
        }
        let valid = matches!(
            (&self.state, &next),
            (ToolState::Requested, ToolState::Validating)
                | (ToolState::Validating, ToolState::WaitingForApproval)
                | (ToolState::Validating, ToolState::Executing)
                | (ToolState::Validating, ToolState::Failed)
                | (ToolState::WaitingForApproval, ToolState::Executing)
                | (ToolState::WaitingForApproval, ToolState::Denied)
                | (ToolState::WaitingForApproval, ToolState::Cancelled)
                | (ToolState::Executing, ToolState::Completed)
                | (ToolState::Executing, ToolState::Failed)
                | (ToolState::Executing, ToolState::Cancelled)
        );
        if !valid {
            return Err("invalid tool transition");
        }
        self.state = next;
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ToolResult {
    pub success: bool,
    pub value: serde_json::Value,
    pub safe_message: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WriteProposal {
    pub target: ResourcePath,
    pub content: String,
    pub content_digest: String,
    pub base_digest: Option<String>,
    pub policy_version: u32,
}

impl WriteProposal {
    /// Digest of every proposal field that can change the approved mutation.
    pub fn approval_argument_digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.target.as_str());
        hasher.update([0]);
        hasher.update(&self.content_digest);
        hasher.update([0]);
        hasher.update(self.base_digest.as_deref().unwrap_or("<new-file>"));
        hasher.update(self.policy_version.to_le_bytes());
        format!("{:x}", hasher.finalize())
    }

    pub fn content_matches_digest(&self) -> bool {
        format!("{:x}", Sha256::digest(self.content.as_bytes())) == self.content_digest
    }
}
