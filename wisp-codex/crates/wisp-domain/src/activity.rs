use crate::{ActivityId, OperationId, ProviderId, SessionId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ActivitySeverity {
    Information,
    Warning,
    Error,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ActivityCategory {
    Application,
    Provider,
    Workspace,
    Tool,
    Approval,
    Interaction,
    Persistence,
    Security,
    Operation,
    Diagnostic,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ActivityEntry {
    pub schema_version: u32,
    pub id: ActivityId,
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
