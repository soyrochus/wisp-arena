//! Provider identity, capabilities, and status (tech spec §9.2, §13.6).

use serde::{Deserialize, Serialize};

use crate::ids::{ModelId, ProviderId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderIdentity {
    pub id: ProviderId,
    pub display_name: String,
    pub implementation_version: Option<String>,
}

/// Capabilities MUST represent observed adapter functionality, not marketing
/// claims (tech spec §9.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub cancellation: bool,
    pub model_discovery: bool,
    pub session_resume: bool,
    pub tool_calls: bool,
    pub structured_elicitation: bool,
    pub freeform_user_input: bool,
    pub usage_reporting: bool,
    pub image_attachments: bool,
}

/// Understandable provider states (tech spec §13.6, `WISP-FR-PROV-004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderStatus {
    NotStarted,
    Starting,
    AuthenticationRequired,
    Ready,
    Busy,
    Unavailable,
    Error { summary: String },
    Stopping,
}

impl ProviderStatus {
    /// Short human-readable label; never colour-only in the UI
    /// (`WISP-QA-ACC-005`).
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::NotStarted => "Not started",
            Self::Starting => "Starting…",
            Self::AuthenticationRequired => "Sign-in required",
            Self::Ready => "Ready",
            Self::Busy => "Working",
            Self::Unavailable => "Unavailable",
            Self::Error { .. } => "Error",
            Self::Stopping => "Stopping…",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDescriptor {
    pub id: ModelId,
    pub display_label: Option<String>,
    /// Optional provider-reported capability notes (free-form, informational).
    pub notes: Option<String>,
}
