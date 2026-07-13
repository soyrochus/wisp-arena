//! Activity journal entries (tech spec §22.1).

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::ids::{OperationId, ProviderId, SessionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ActivitySeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActivityCategory {
    Application,
    Provider,
    Workspace,
    Tool,
    Approval,
    Interaction,
    Persistence,
    Security,
    Diagnostic,
}

impl ActivityCategory {
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Application => "Application",
            Self::Provider => "Provider",
            Self::Workspace => "Workspace",
            Self::Tool => "Tool",
            Self::Approval => "Approval",
            Self::Interaction => "Interaction",
            Self::Persistence => "Persistence",
            Self::Security => "Security",
            Self::Diagnostic => "Diagnostic",
        }
    }
}

/// A normalised, provider-neutral, redacted activity record.
///
/// `summary` must already be understandable in plain language; `details`
/// carries expandable technical detail (`WISP-FR-ACT-004`). Neither field may
/// contain credentials or hidden provider reasoning (`WISP-TS-OBS-001`,
/// `WISP-TS-SEC-005`) — construction goes through the journal's redaction
/// layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityEntry {
    pub id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub timestamp: OffsetDateTime,
    pub severity: ActivitySeverity,
    pub category: ActivityCategory,
    pub session_id: Option<SessionId>,
    pub operation_id: Option<OperationId>,
    pub provider: Option<ProviderId>,
    pub summary: String,
    pub details: Option<serde_json::Value>,
    pub security_relevant: bool,
}

impl ActivityEntry {
    #[must_use]
    pub fn new(
        category: ActivityCategory,
        severity: ActivitySeverity,
        summary: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            timestamp: OffsetDateTime::now_utc(),
            severity,
            category,
            session_id: None,
            operation_id: None,
            provider: None,
            summary: summary.into(),
            details: None,
            security_relevant: false,
        }
    }

    #[must_use]
    pub fn info(category: ActivityCategory, summary: impl Into<String>) -> Self {
        Self::new(category, ActivitySeverity::Info, summary)
    }

    #[must_use]
    pub fn warning(category: ActivityCategory, summary: impl Into<String>) -> Self {
        Self::new(category, ActivitySeverity::Warning, summary)
    }

    #[must_use]
    pub fn error(category: ActivityCategory, summary: impl Into<String>) -> Self {
        Self::new(category, ActivitySeverity::Error, summary)
    }

    #[must_use]
    pub fn with_session(mut self, session_id: SessionId) -> Self {
        self.session_id = Some(session_id);
        self
    }

    #[must_use]
    pub fn with_operation(mut self, operation_id: OperationId) -> Self {
        self.operation_id = Some(operation_id);
        self
    }

    #[must_use]
    pub fn with_provider(mut self, provider: ProviderId) -> Self {
        self.provider = Some(provider);
        self
    }

    #[must_use]
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }

    #[must_use]
    pub fn security_relevant(mut self) -> Self {
        self.security_relevant = true;
        self
    }
}
