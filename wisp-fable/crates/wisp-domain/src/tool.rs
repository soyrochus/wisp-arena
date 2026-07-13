//! Tool request model and tool-call state machine (tech spec §15).

use serde::{Deserialize, Serialize};

use crate::ids::{OperationId, ToolCallId};

/// A provider-originated tool request. Arguments are untrusted until the
/// Tool Broker validates them against the typed schema
/// (`WISP-SEC-TOOL-002`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolRequest {
    pub call_id: ToolCallId,
    /// Provider-side call identifier used for at-most-once execution
    /// (`WISP-TS-TOOL-002`).
    pub provider_call_id: String,
    pub operation_id: OperationId,
    pub tool_name: String,
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolCallState {
    Requested,
    Validating,
    WaitingForApproval,
    Executing,
    Completed,
    Denied,
    Cancelled,
    Failed,
}

impl ToolCallState {
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Denied | Self::Cancelled | Self::Failed
        )
    }

    /// Valid transitions of the §15.2 state machine
    /// (`WISP-TS-TOOL-001`: exactly one terminal state).
    #[must_use]
    pub fn can_transition_to(&self, to: Self) -> bool {
        use ToolCallState as S;
        if self.is_terminal() {
            return false;
        }
        matches!(
            (self, to),
            (S::Requested, S::Validating)
                | (S::Requested, S::Denied | S::Cancelled | S::Failed)
                | (S::Validating, S::WaitingForApproval | S::Executing)
                | (S::Validating, S::Denied | S::Cancelled | S::Failed)
                | (S::WaitingForApproval, S::Executing)
                | (S::WaitingForApproval, S::Denied | S::Cancelled | S::Failed)
                | (S::Executing, S::Completed | S::Cancelled | S::Failed)
        )
    }
}

/// Structured tool failure returned to the provider — never a raw panic or
/// arbitrary host error string (`WISP-TS-COP-027`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolError {
    /// Machine-readable error class: `validation`, `denied`, `not-found`,
    /// `too-large`, `unsupported`, `cancelled`, `execution`.
    pub code: String,
    /// Safe human-readable explanation.
    pub message: String,
}

impl ToolError {
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    #[must_use]
    pub fn validation(message: impl Into<String>) -> Self {
        Self::new("validation", message)
    }

    #[must_use]
    pub fn denied(message: impl Into<String>) -> Self {
        Self::new("denied", message)
    }
}

/// Structured tool outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToolResult {
    Success { payload: serde_json::Value },
    Failure { error: ToolError },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_states_accept_nothing() {
        use ToolCallState as S;
        for terminal in [S::Completed, S::Denied, S::Cancelled, S::Failed] {
            for target in [
                S::Requested,
                S::Validating,
                S::WaitingForApproval,
                S::Executing,
                S::Completed,
                S::Denied,
                S::Cancelled,
                S::Failed,
            ] {
                assert!(
                    !terminal.can_transition_to(target),
                    "{terminal:?} -> {target:?} must be rejected"
                );
            }
        }
    }

    #[test]
    fn happy_path_with_approval() {
        use ToolCallState as S;
        assert!(S::Requested.can_transition_to(S::Validating));
        assert!(S::Validating.can_transition_to(S::WaitingForApproval));
        assert!(S::WaitingForApproval.can_transition_to(S::Executing));
        assert!(S::Executing.can_transition_to(S::Completed));
    }

    #[test]
    fn execution_cannot_skip_validation() {
        use ToolCallState as S;
        assert!(!S::Requested.can_transition_to(S::Executing));
        assert!(!S::Requested.can_transition_to(S::WaitingForApproval));
    }
}
