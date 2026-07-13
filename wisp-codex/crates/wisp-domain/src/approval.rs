use crate::{ApprovalId, OperationId, ProviderId, ResourcePath, SessionId, ToolCallId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ApprovalDecision {
    Reject,
    AllowOnce,
    AllowForSession,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ApprovalStatus {
    Pending,
    Resolved(ApprovalDecision),
    Invalidated,
    Expired,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ApprovalRequest {
    pub schema_version: u32,
    pub id: ApprovalId,
    pub session_id: SessionId,
    pub operation_id: OperationId,
    pub tool_call_id: ToolCallId,
    pub provider: ProviderId,
    pub action: String,
    pub target: ResourcePath,
    pub reason: Option<String>,
    pub argument_digest: String,
    pub policy_version: u32,
    pub fingerprint: String,
    pub status: ApprovalStatus,
}

impl ApprovalRequest {
    pub fn fingerprint(
        operation: OperationId,
        tool: ToolCallId,
        target: &ResourcePath,
        digest: &str,
        policy_version: u32,
    ) -> String {
        let mut hasher = Sha256::new();
        hasher.update(operation.to_string());
        hasher.update([0]);
        hasher.update(tool.to_string());
        hasher.update([0]);
        hasher.update(target.as_str());
        hasher.update([0]);
        hasher.update(digest);
        hasher.update(policy_version.to_le_bytes());
        format!("{:x}", hasher.finalize())
    }

    pub fn resolve(
        &mut self,
        decision: ApprovalDecision,
        fingerprint: &str,
    ) -> Result<(), &'static str> {
        if self.status != ApprovalStatus::Pending {
            return Err("approval is not pending");
        }
        if self.fingerprint != fingerprint {
            self.status = ApprovalStatus::Invalidated;
            return Err("approval fingerprint changed");
        }
        self.status = ApprovalStatus::Resolved(decision);
        Ok(())
    }
}
