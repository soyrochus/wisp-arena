//! Typed error model (tech spec §20).

use serde::{Deserialize, Serialize};

use crate::ids::{OperationId, SessionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WispErrorKind {
    Workspace,
    ProviderUnavailable,
    AuthenticationRequired,
    ProviderProtocol,
    UnsupportedCapability,
    InvalidProviderEvent,
    ToolValidation,
    ToolDenied,
    ToolExecution,
    InteractionCancelled,
    Persistence,
    Configuration,
    Cancelled,
    Internal,
}

/// A typed WISP error carrying a safe user summary.
///
/// The user-facing fields never contain tokens, absolute local paths, or raw
/// provider payloads (`WISP-TS-COP-039`); such detail belongs in redacted
/// local diagnostics only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{kind:?}: {summary}")]
pub struct WispError {
    pub kind: WispErrorKind,
    /// Safe, plain-language description of what failed.
    pub summary: String,
    /// Optional plain-language suggestion for what to do next.
    pub next_action: Option<String>,
    /// Short redacted diagnostic code for correlation with local logs.
    pub diagnostic_code: Option<String>,
    pub session_id: Option<SessionId>,
    pub operation_id: Option<OperationId>,
}

impl WispError {
    #[must_use]
    pub fn new(kind: WispErrorKind, summary: impl Into<String>) -> Self {
        Self {
            kind,
            summary: summary.into(),
            next_action: None,
            diagnostic_code: None,
            session_id: None,
            operation_id: None,
        }
    }

    #[must_use]
    pub fn with_next_action(mut self, next_action: impl Into<String>) -> Self {
        self.next_action = Some(next_action.into());
        self
    }

    #[must_use]
    pub fn with_diagnostic_code(mut self, code: impl Into<String>) -> Self {
        self.diagnostic_code = Some(code.into());
        self
    }

    #[must_use]
    pub fn with_operation(mut self, operation_id: OperationId) -> Self {
        self.operation_id = Some(operation_id);
        self
    }

    #[must_use]
    pub fn with_session(mut self, session_id: SessionId) -> Self {
        self.session_id = Some(session_id);
        self
    }

    #[must_use]
    pub fn workspace(summary: impl Into<String>) -> Self {
        Self::new(WispErrorKind::Workspace, summary)
    }

    #[must_use]
    pub fn internal(summary: impl Into<String>) -> Self {
        Self::new(WispErrorKind::Internal, summary)
    }

    #[must_use]
    pub fn cancelled() -> Self {
        Self::new(WispErrorKind::Cancelled, "The operation was cancelled")
    }
}
