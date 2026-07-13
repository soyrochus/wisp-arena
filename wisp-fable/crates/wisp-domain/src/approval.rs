//! Approval requests, decisions, and fingerprint integrity
//! (tech spec §16, design D5).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::ids::{ApprovalId, OperationId, SessionId};
use crate::provider::ProviderIdentity;
use crate::resource::ResourcePath;

/// Version of the approval policy included in every fingerprint; bump when
/// the semantics of an action class change.
pub const POLICY_VERSION: u32 = 1;

/// The consequential action being approved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApprovalAction {
    /// Write the content identified by `content_sha256` to the target path.
    WriteFile { content_sha256: String },
    /// A provider-originated permission request WISP could interpret but
    /// that maps to no specific WISP tool (bridged SDK permission).
    ProviderPermission { permission_kind: String },
}

impl ApprovalAction {
    /// Stable action-class name used in policy keys and fingerprints.
    #[must_use]
    pub fn class(&self) -> &'static str {
        match self {
            Self::WriteFile { .. } => "write-file",
            Self::ProviderPermission { .. } => "provider-permission",
        }
    }
}

/// SHA-256 fingerprint over the canonical serialisation of the material
/// approval fields (design D5). If any material field changes, the
/// fingerprint changes and the previous approval is invalid
/// (`WISP-TS-APP-002`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ApprovalFingerprint(pub String);

impl ApprovalFingerprint {
    #[must_use]
    pub fn compute(
        operation_id: OperationId,
        tool_name: &str,
        target: Option<&ResourcePath>,
        action: &ApprovalAction,
    ) -> Self {
        let mut hasher = Sha256::new();
        // Canonical serialisation: length-prefixed fields, fixed order.
        let mut feed = |label: &str, value: &str| {
            hasher.update(label.as_bytes());
            hasher.update(b":");
            hasher.update((value.len() as u64).to_be_bytes());
            hasher.update(value.as_bytes());
            hasher.update(b";");
        };
        feed("op", &operation_id.to_string());
        feed("tool", tool_name);
        feed("target", target.map_or("", |t| t.as_str()));
        feed("class", action.class());
        match action {
            ApprovalAction::WriteFile { content_sha256 } => feed("content", content_sha256),
            ApprovalAction::ProviderPermission { permission_kind } => {
                feed("permission", permission_kind);
            }
        }
        feed("policy", &POLICY_VERSION.to_string());
        Self(hex::encode(hasher.finalize()))
    }
}

/// Key for session-scoped grants: action class plus target scope, not the
/// fingerprint (design D5, `WISP-SEC-APP-008`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PolicyKey {
    pub action_class: String,
    pub target: Option<ResourcePath>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub id: ApprovalId,
    pub session_id: SessionId,
    pub operation_id: OperationId,
    pub provider: ProviderIdentity,
    pub action: ApprovalAction,
    pub target: Option<ResourcePath>,
    /// Plain-language description of the requested action.
    pub summary: String,
    /// Provider-supplied reason, when available.
    pub reason: Option<String>,
    pub fingerprint: ApprovalFingerprint,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

impl ApprovalRequest {
    #[must_use]
    pub fn policy_key(&self) -> PolicyKey {
        PolicyKey {
            action_class: self.action.class().to_owned(),
            target: self.target.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApprovalDecision {
    AllowOnce,
    AllowForSession,
    Reject,
}

impl ApprovalDecision {
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::AllowOnce => "Allow once",
            Self::AllowForSession => "Allow for this session",
            Self::Reject => "Reject",
        }
    }
}

/// Final outcome of an approval request as delivered back to the
/// requesting provider or tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApprovalOutcome {
    Approved,
    /// Presented to the operation as a normal structured denial, not an
    /// application failure (`WISP-FR-ERR-011`).
    Rejected,
    /// The request stopped being current (operation terminated, action
    /// changed, or the application is shutting down).
    Invalidated,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_action(hash: &str) -> ApprovalAction {
        ApprovalAction::WriteFile {
            content_sha256: hash.to_owned(),
        }
    }

    #[test]
    fn fingerprint_is_deterministic() {
        let op = OperationId::new();
        let target = ResourcePath::parse("reports/summary.md").unwrap();
        let a = ApprovalFingerprint::compute(op, "wisp_apply_approved_write", Some(&target),
            &sample_action("abc"));
        let b = ApprovalFingerprint::compute(op, "wisp_apply_approved_write", Some(&target),
            &sample_action("abc"));
        assert_eq!(a, b);
    }

    #[test]
    fn fingerprint_changes_with_content() {
        let op = OperationId::new();
        let target = ResourcePath::parse("reports/summary.md").unwrap();
        let a = ApprovalFingerprint::compute(op, "t", Some(&target), &sample_action("abc"));
        let b = ApprovalFingerprint::compute(op, "t", Some(&target), &sample_action("abd"));
        assert_ne!(a, b, "different content hash must produce a different fingerprint");
    }

    #[test]
    fn fingerprint_changes_with_target() {
        let op = OperationId::new();
        let t1 = ResourcePath::parse("a.md").unwrap();
        let t2 = ResourcePath::parse("b.md").unwrap();
        let a = ApprovalFingerprint::compute(op, "t", Some(&t1), &sample_action("abc"));
        let b = ApprovalFingerprint::compute(op, "t", Some(&t2), &sample_action("abc"));
        assert_ne!(a, b);
    }

    #[test]
    fn fingerprint_changes_with_operation() {
        let target = ResourcePath::parse("a.md").unwrap();
        let a = ApprovalFingerprint::compute(OperationId::new(), "t", Some(&target),
            &sample_action("abc"));
        let b = ApprovalFingerprint::compute(OperationId::new(), "t", Some(&target),
            &sample_action("abc"));
        assert_ne!(a, b);
    }

    #[test]
    fn field_boundaries_cannot_collide() {
        // "ab"+"c" vs "a"+"bc" must hash differently thanks to length
        // prefixes in the canonical serialisation.
        let op = OperationId::new();
        let a = ApprovalFingerprint::compute(op, "ab", None, &sample_action("c"));
        let b = ApprovalFingerprint::compute(op, "a", None, &sample_action("bc"));
        assert_ne!(a, b);
    }
}
