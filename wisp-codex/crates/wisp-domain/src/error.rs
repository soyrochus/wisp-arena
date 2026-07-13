use crate::{OperationId, SessionId};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Debug, Deserialize, Eq, Error, PartialEq, Serialize)]
pub enum WispErrorKind {
    #[error("workspace error")]
    Workspace,
    #[error("provider unavailable")]
    ProviderUnavailable,
    #[error("authentication required")]
    AuthenticationRequired,
    #[error("provider protocol error")]
    ProviderProtocol,
    #[error("unsupported capability")]
    UnsupportedCapability,
    #[error("invalid provider event")]
    InvalidProviderEvent,
    #[error("tool validation error")]
    ToolValidation,
    #[error("tool denied")]
    ToolDenied,
    #[error("tool execution error")]
    ToolExecution,
    #[error("interaction cancelled")]
    InteractionCancelled,
    #[error("persistence error")]
    Persistence,
    #[error("configuration error")]
    Configuration,
    #[error("cancelled")]
    Cancelled,
    #[error("internal error")]
    Internal,
}

#[derive(Clone, Debug, Deserialize, Error, PartialEq, Serialize)]
#[error("{summary}")]
pub struct WispError {
    pub kind: WispErrorKind,
    pub summary: String,
    pub next_action: Option<String>,
    pub diagnostic_code: String,
    pub session_id: Option<SessionId>,
    pub operation_id: Option<OperationId>,
}

impl WispError {
    pub fn safe(
        kind: WispErrorKind,
        summary: impl Into<String>,
        diagnostic_code: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            summary: summary.into(),
            next_action: None,
            diagnostic_code: redact(&diagnostic_code.into()),
            session_id: None,
            operation_id: None,
        }
    }
}

pub fn redact(value: &str) -> String {
    let mut words = Vec::new();
    let mut redact_next = false;
    for word in value.split_whitespace() {
        let upper = word.to_ascii_uppercase();
        let lower = word.to_ascii_lowercase();
        let secret_prefix = ["ghp_", "gho_", "ghu_", "ghs_", "github_pat_", "sk-"]
            .iter()
            .any(|prefix| lower.contains(prefix));
        let sensitive_key = ["TOKEN", "SECRET", "PASSWORD", "AUTHORIZATION", "API_KEY"]
            .iter()
            .any(|marker| upper.contains(marker));
        let sensitive =
            redact_next || secret_prefix || sensitive_key || upper.starts_with("BEARER");
        words.push(if sensitive { "[REDACTED]" } else { word });
        redact_next = upper == "BEARER"
            || upper.ends_with("TOKEN:")
            || upper.ends_with("SECRET:")
            || upper.ends_with("PASSWORD:")
            || upper.ends_with("AUTHORIZATION:");
    }
    words.join(" ")
}
