use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};
use tokio::sync::oneshot;
use wisp_domain::{ApprovalDecision, ApprovalId, ApprovalRequest, ApprovalStatus, OperationId};

struct Pending {
    request: ApprovalRequest,
    policy_key: String,
    response: Option<oneshot::Sender<ApprovalDecision>>,
}
#[derive(Default)]
pub struct ApprovalBroker {
    pending: Mutex<HashMap<ApprovalId, Pending>>,
    session_grants: Mutex<HashSet<String>>,
    resolved: Mutex<HashMap<ApprovalId, ApprovalRequest>>,
}
impl ApprovalBroker {
    pub fn pending_request(&self, id: ApprovalId) -> Option<ApprovalRequest> {
        self.pending
            .lock()
            .expect("approval map poisoned")
            .get(&id)
            .map(|pending| pending.request.clone())
    }
    pub fn request(
        &self,
        request: ApprovalRequest,
        policy_key: String,
    ) -> Result<oneshot::Receiver<ApprovalDecision>, &'static str> {
        if request.status != ApprovalStatus::Pending {
            return Err("approval must begin pending");
        }
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().expect("approval map poisoned").insert(
            request.id,
            Pending {
                request,
                policy_key,
                response: Some(sender),
            },
        );
        Ok(receiver)
    }
    pub fn resolve(
        &self,
        id: ApprovalId,
        decision: ApprovalDecision,
        fingerprint: &str,
    ) -> Result<ApprovalRequest, &'static str> {
        let mut pending = self.pending.lock().expect("approval map poisoned");
        let mut item = pending.remove(&id).ok_or("approval is no longer pending")?;
        item.request.resolve(decision.clone(), fingerprint)?;
        if decision == ApprovalDecision::AllowForSession {
            self.session_grants
                .lock()
                .expect("grant set poisoned")
                .insert(item.policy_key);
        }
        if let Some(sender) = item.response.take() {
            let _ = sender.send(decision);
        }
        self.resolved
            .lock()
            .expect("resolved map poisoned")
            .insert(id, item.request.clone());
        Ok(item.request)
    }
    pub fn has_session_grant(&self, policy_key: &str) -> bool {
        self.session_grants
            .lock()
            .expect("grant set poisoned")
            .contains(policy_key)
    }
    pub fn is_authorized(&self, id: ApprovalId, fingerprint: &str) -> bool {
        self.resolved
            .lock()
            .expect("resolved map poisoned")
            .get(&id)
            .is_some_and(|request| {
                request.fingerprint == fingerprint
                    && matches!(
                        request.status,
                        ApprovalStatus::Resolved(
                            ApprovalDecision::AllowOnce | ApprovalDecision::AllowForSession
                        )
                    )
            })
    }
    pub fn invalidate_operation(&self, operation: OperationId) {
        let mut pending = self.pending.lock().expect("approval map poisoned");
        let ids: Vec<_> = pending
            .iter()
            .filter(|(_, item)| item.request.operation_id == operation)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(mut item) = pending.remove(&id) {
                item.request.status = ApprovalStatus::Invalidated;
                drop(item.response.take());
                self.resolved
                    .lock()
                    .expect("resolved map poisoned")
                    .insert(id, item.request);
            }
        }
    }
}
