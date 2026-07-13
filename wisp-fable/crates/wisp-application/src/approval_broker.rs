//! Approval Broker (tech spec §16, design D5, task 3.5).
//!
//! WISP-owned: session-scoped grants live here, never in a provider
//! adapter (`WISP-TS-COP-031`), and disappear on session end or restart
//! (`WISP-TS-APP-003` — the broker is purely in-memory).

use std::collections::{HashMap, HashSet};

use tokio::sync::oneshot;

use wisp_domain::{
    ApprovalDecision, ApprovalFingerprint, ApprovalId, ApprovalOutcome, ApprovalRequest,
    OperationId, PolicyKey, SessionId,
};

/// Result of presenting a decision to the broker.
#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// The request is no longer pending; the decision is ignored
    /// (`WISP-TS-APP-001`).
    NotPending,
}

struct Pending {
    request: ApprovalRequest,
    respond: oneshot::Sender<ApprovalOutcome>,
}

#[derive(Default)]
pub struct ApprovalBroker {
    pending: HashMap<ApprovalId, Pending>,
    session_grants: HashMap<SessionId, HashSet<PolicyKey>>,
}

impl ApprovalBroker {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a request. Returns `None` plus an immediate outcome when a
    /// session-scoped grant already covers the policy key; otherwise the
    /// request becomes pending and the returned receiver resolves with the
    /// user's decision (or invalidation).
    pub fn submit(
        &mut self,
        request: ApprovalRequest,
    ) -> SubmitResult {
        let key = request.policy_key();
        if self
            .session_grants
            .get(&request.session_id)
            .is_some_and(|grants| grants.contains(&key))
        {
            return SubmitResult::AlreadyGranted;
        }
        let (respond, receiver) = oneshot::channel();
        self.pending.insert(
            request.id,
            Pending {
                request,
                respond,
            },
        );
        SubmitResult::Pending(receiver)
    }

    /// Apply a user decision to a pending request. The caller supplies the
    /// fingerprint of the artefact the user actually saw; a mismatch (the
    /// action changed while pending) invalidates instead of approving
    /// (`WISP-TS-APP-002`).
    pub fn resolve(
        &mut self,
        approval_id: ApprovalId,
        decision: ApprovalDecision,
        seen_fingerprint: &ApprovalFingerprint,
    ) -> Result<(ApprovalRequest, ApprovalOutcome), ResolveError> {
        let Some(pending) = self.pending.remove(&approval_id) else {
            return Err(ResolveError::NotPending);
        };
        if &pending.request.fingerprint != seen_fingerprint {
            let _ = pending.respond.send(ApprovalOutcome::Invalidated);
            return Ok((pending.request, ApprovalOutcome::Invalidated));
        }
        let outcome = match decision {
            ApprovalDecision::Reject => ApprovalOutcome::Rejected,
            ApprovalDecision::AllowOnce => ApprovalOutcome::Approved,
            ApprovalDecision::AllowForSession => {
                self.session_grants
                    .entry(pending.request.session_id)
                    .or_default()
                    .insert(pending.request.policy_key());
                ApprovalOutcome::Approved
            }
        };
        let _ = pending.respond.send(outcome);
        Ok((pending.request, outcome))
    }

    /// Look up a pending request (for rendering).
    #[must_use]
    pub fn pending_request(&self, approval_id: ApprovalId) -> Option<&ApprovalRequest> {
        self.pending.get(&approval_id).map(|p| &p.request)
    }

    /// Invalidate every pending approval of a terminating operation
    /// (`WISP-FR-OP-008`). Returns the invalidated requests for audit.
    pub fn invalidate_operation(&mut self, operation_id: OperationId) -> Vec<ApprovalRequest> {
        let ids: Vec<ApprovalId> = self
            .pending
            .iter()
            .filter(|(_, p)| p.request.operation_id == operation_id)
            .map(|(id, _)| *id)
            .collect();
        let mut invalidated = Vec::new();
        for id in ids {
            if let Some(pending) = self.pending.remove(&id) {
                let _ = pending.respond.send(ApprovalOutcome::Invalidated);
                invalidated.push(pending.request);
            }
        }
        invalidated
    }

    /// Session end clears its grants and invalidates its pending requests.
    pub fn clear_session(&mut self, session_id: SessionId) {
        self.session_grants.remove(&session_id);
        let ids: Vec<ApprovalId> = self
            .pending
            .iter()
            .filter(|(_, p)| p.request.session_id == session_id)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(pending) = self.pending.remove(&id) {
                let _ = pending.respond.send(ApprovalOutcome::Invalidated);
            }
        }
    }
}

pub enum SubmitResult {
    /// A session-scoped grant covers this policy key.
    AlreadyGranted,
    /// Wait for the user's decision.
    Pending(oneshot::Receiver<ApprovalOutcome>),
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;
    use wisp_domain::{ApprovalAction, ProviderId, ProviderIdentity, ResourcePath};

    fn request(session: SessionId, operation: OperationId, hash: &str) -> ApprovalRequest {
        let target = ResourcePath::parse("out/file.md").unwrap();
        let action = ApprovalAction::WriteFile {
            content_sha256: hash.into(),
        };
        let fingerprint = ApprovalFingerprint::compute(
            operation,
            "wisp_apply_approved_write",
            Some(&target),
            &action,
        );
        ApprovalRequest {
            id: ApprovalId::new(),
            session_id: session,
            operation_id: operation,
            provider: ProviderIdentity {
                id: ProviderId("mock".into()),
                display_name: "Mock".into(),
                implementation_version: None,
            },
            action,
            target: Some(target),
            summary: "Write out/file.md".into(),
            reason: None,
            fingerprint,
            created_at: OffsetDateTime::now_utc(),
        }
    }

    #[tokio::test]
    async fn allow_once_is_single_use() {
        let mut broker = ApprovalBroker::new();
        let session = SessionId::new();
        let op = OperationId::new();

        let first = request(session, op, "h1");
        let fp = first.fingerprint.clone();
        let id = first.id;
        let SubmitResult::Pending(rx) = broker.submit(first) else {
            panic!("must be pending");
        };
        broker.resolve(id, ApprovalDecision::AllowOnce, &fp).unwrap();
        assert_eq!(rx.await.unwrap(), ApprovalOutcome::Approved);

        // A second identical action still needs a decision.
        let second = request(session, op, "h1");
        assert!(matches!(broker.submit(second), SubmitResult::Pending(_)));
    }

    #[tokio::test]
    async fn allow_for_session_covers_same_policy_key_only() {
        let mut broker = ApprovalBroker::new();
        let session = SessionId::new();
        let op = OperationId::new();

        let first = request(session, op, "h1");
        let fp = first.fingerprint.clone();
        let id = first.id;
        let SubmitResult::Pending(_rx) = broker.submit(first) else {
            panic!()
        };
        broker
            .resolve(id, ApprovalDecision::AllowForSession, &fp)
            .unwrap();

        // Same action class and target: granted without a prompt.
        assert!(matches!(
            broker.submit(request(session, op, "h2")),
            SubmitResult::AlreadyGranted
        ));

        // Different target: needs a fresh decision.
        let mut other = request(session, op, "h2");
        other.target = Some(ResourcePath::parse("other.md").unwrap());
        assert!(matches!(broker.submit(other), SubmitResult::Pending(_)));

        // Different session: needs a fresh decision.
        assert!(matches!(
            broker.submit(request(SessionId::new(), op, "h2")),
            SubmitResult::Pending(_)
        ));
    }

    #[tokio::test]
    async fn stale_decision_is_ignored() {
        let mut broker = ApprovalBroker::new();
        let req = request(SessionId::new(), OperationId::new(), "h");
        let fp = req.fingerprint.clone();
        let id = req.id;
        let SubmitResult::Pending(rx) = broker.submit(req) else {
            panic!()
        };
        broker.resolve(id, ApprovalDecision::AllowOnce, &fp).unwrap();
        // Second decision for the same id: no longer pending.
        assert_eq!(
            broker.resolve(id, ApprovalDecision::AllowOnce, &fp),
            Err(ResolveError::NotPending)
        );
        assert_eq!(rx.await.unwrap(), ApprovalOutcome::Approved);
    }

    #[tokio::test]
    async fn fingerprint_mismatch_invalidates() {
        let mut broker = ApprovalBroker::new();
        let req = request(SessionId::new(), OperationId::new(), "h");
        let id = req.id;
        let SubmitResult::Pending(rx) = broker.submit(req) else {
            panic!()
        };
        let stale = ApprovalFingerprint("different".into());
        let (_, outcome) = broker
            .resolve(id, ApprovalDecision::AllowOnce, &stale)
            .unwrap();
        assert_eq!(outcome, ApprovalOutcome::Invalidated);
        assert_eq!(rx.await.unwrap(), ApprovalOutcome::Invalidated);
    }

    #[tokio::test]
    async fn terminating_operation_invalidates_pending() {
        let mut broker = ApprovalBroker::new();
        let op = OperationId::new();
        let req = request(SessionId::new(), op, "h");
        let SubmitResult::Pending(rx) = broker.submit(req) else {
            panic!()
        };
        let invalidated = broker.invalidate_operation(op);
        assert_eq!(invalidated.len(), 1);
        assert_eq!(rx.await.unwrap(), ApprovalOutcome::Invalidated);
    }
}
