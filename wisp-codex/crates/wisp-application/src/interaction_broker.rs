use std::{collections::HashMap, sync::Mutex};
use tokio::sync::oneshot;
use wisp_domain::{InteractionId, InteractionRequest, OperationId};

#[derive(Clone, Debug, PartialEq)]
pub enum InteractionOutcome {
    Submitted(serde_json::Value),
    Cancelled,
    Unsupported,
}
struct Pending {
    request: InteractionRequest,
    response: Option<oneshot::Sender<InteractionOutcome>>,
}
#[derive(Default)]
pub struct InteractionBroker {
    pending: Mutex<HashMap<InteractionId, Pending>>,
}
impl InteractionBroker {
    pub fn request(
        &self,
        request: InteractionRequest,
    ) -> Result<oneshot::Receiver<InteractionOutcome>, &'static str> {
        if !request.pending {
            return Err("interaction must begin pending");
        }
        let (sender, receiver) = oneshot::channel();
        self.pending
            .lock()
            .expect("interaction map poisoned")
            .insert(
                request.id,
                Pending {
                    request,
                    response: Some(sender),
                },
            );
        Ok(receiver)
    }
    pub fn submit(
        &self,
        id: InteractionId,
        values: serde_json::Value,
    ) -> Result<InteractionRequest, String> {
        let mut pending = self.pending.lock().expect("interaction map poisoned");
        pending
            .get(&id)
            .ok_or("interaction is no longer pending")?
            .request
            .validate_response(&values)?;
        let mut item = pending.remove(&id).expect("validated pending interaction");
        item.request.pending = false;
        if let Some(sender) = item.response.take() {
            let _ = sender.send(InteractionOutcome::Submitted(values));
        }
        Ok(item.request)
    }
    pub fn cancel(&self, id: InteractionId) -> Result<InteractionRequest, &'static str> {
        let mut item = self
            .pending
            .lock()
            .expect("interaction map poisoned")
            .remove(&id)
            .ok_or("interaction is no longer pending")?;
        item.request.pending = false;
        if let Some(sender) = item.response.take() {
            let _ = sender.send(InteractionOutcome::Cancelled);
        }
        Ok(item.request)
    }
    pub fn invalidate_operation(&self, operation: OperationId) {
        let mut pending = self.pending.lock().expect("interaction map poisoned");
        let ids: Vec<_> = pending
            .iter()
            .filter(|(_, item)| item.request.operation_id == operation)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(mut item) = pending.remove(&id)
                && let Some(sender) = item.response.take()
            {
                let _ = sender.send(InteractionOutcome::Cancelled);
            }
        }
    }
}
