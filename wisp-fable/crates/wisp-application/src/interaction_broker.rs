//! Interaction Broker (task 3.5): correlates structured interaction
//! requests (forms, questions) with asynchronous user responses, validates
//! values a final time before they return to the provider
//! (`WISP-TS-COP-033`), and invalidates on operation termination.

use std::collections::HashMap;

use tokio::sync::oneshot;

use wisp_domain::{
    FormSpec, InteractionId, InteractionRequest, InteractionResponse, OperationId, WispError,
    WispErrorKind,
};

struct Pending {
    request: InteractionRequest,
    respond: oneshot::Sender<InteractionResponse>,
}

#[derive(Default)]
pub struct InteractionBroker {
    pending: HashMap<InteractionId, Pending>,
}

impl InteractionBroker {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a request; the receiver resolves with the user's response.
    pub fn submit(
        &mut self,
        request: InteractionRequest,
    ) -> oneshot::Receiver<InteractionResponse> {
        let (respond, receiver) = oneshot::channel();
        self.pending.insert(request.id(), Pending { request, respond });
        receiver
    }

    #[must_use]
    pub fn pending_request(&self, id: InteractionId) -> Option<&InteractionRequest> {
        self.pending.get(&id).map(|p| &p.request)
    }

    /// Submit validated form values. Validation runs here again — the
    /// broker is the last line before values reach the provider.
    pub fn submit_form_values(
        &mut self,
        id: InteractionId,
        values: serde_json::Value,
    ) -> Result<FormSpecOutcome, WispError> {
        let Some(pending) = self.pending.get(&id) else {
            return Err(WispError::new(
                WispErrorKind::InteractionCancelled,
                "This request is no longer active",
            ));
        };
        let InteractionRequest::Form { spec, .. } = &pending.request else {
            return Err(WispError::new(
                WispErrorKind::ToolValidation,
                "This interaction is not a form",
            ));
        };
        if let Err(validation) = spec.validate(&values) {
            // Leave the request pending so the user can correct the value.
            return Ok(FormSpecOutcome::Invalid {
                message: validation.to_string(),
            });
        }
        let pending = self.pending.remove(&id).expect("checked above");
        let _ = pending
            .respond
            .send(InteractionResponse::Submitted { values });
        Ok(FormSpecOutcome::Accepted)
    }

    /// Answer a question interaction.
    pub fn answer_question(
        &mut self,
        id: InteractionId,
        answer: String,
    ) -> Result<(), WispError> {
        let Some(pending) = self.pending.get(&id) else {
            return Err(WispError::new(
                WispErrorKind::InteractionCancelled,
                "This question is no longer active",
            ));
        };
        let InteractionRequest::Question {
            choices,
            allow_freeform,
            ..
        } = &pending.request
        else {
            return Err(WispError::new(
                WispErrorKind::ToolValidation,
                "This interaction is not a question",
            ));
        };
        if !allow_freeform && !choices.iter().any(|c| c == &answer) {
            return Err(WispError::new(
                WispErrorKind::ToolValidation,
                "The answer must be one of the offered choices",
            ));
        }
        let pending = self.pending.remove(&id).expect("checked above");
        let _ = pending.respond.send(InteractionResponse::Answered { answer });
        Ok(())
    }

    /// The user dismissed the interaction.
    pub fn cancel(&mut self, id: InteractionId) {
        if let Some(pending) = self.pending.remove(&id) {
            let _ = pending.respond.send(InteractionResponse::Cancelled);
        }
    }

    /// Invalidate all pending interactions of a terminating operation.
    pub fn invalidate_operation(&mut self, operation_id: OperationId) -> Vec<InteractionId> {
        let ids: Vec<InteractionId> = self
            .pending
            .iter()
            .filter(|(_, p)| p.request.operation_id() == operation_id)
            .map(|(id, _)| *id)
            .collect();
        for id in &ids {
            if let Some(pending) = self.pending.remove(id) {
                let _ = pending.respond.send(InteractionResponse::Cancelled);
            }
        }
        ids
    }

    /// Readable session record of a submission (`WISP-FR-ART-FORM-005`).
    #[must_use]
    pub fn readable_record(spec: &FormSpec, values: &serde_json::Value) -> String {
        let mut lines = vec![format!("Form '{}' submitted:", spec.title)];
        for field in &spec.fields {
            let value = values
                .get(&field.key)
                .map(|v| match v {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .unwrap_or_else(|| "—".into());
            lines.push(format!("  • {}: {}", field.label, value));
        }
        lines.join("\n")
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum FormSpecOutcome {
    Accepted,
    /// Field-level validation failed; the form stays pending.
    Invalid { message: String },
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wisp_domain::{FormField, FormFieldKind};

    fn form_request(operation_id: OperationId) -> InteractionRequest {
        InteractionRequest::Form {
            id: InteractionId::new(),
            operation_id,
            spec: FormSpec {
                title: "T".into(),
                description: None,
                fields: vec![FormField {
                    key: "name".into(),
                    label: "Name".into(),
                    kind: FormFieldKind::Text,
                    required: true,
                    help: None,
                }],
            },
        }
    }

    #[tokio::test]
    async fn valid_submission_resolves() {
        let mut broker = InteractionBroker::new();
        let request = form_request(OperationId::new());
        let id = request.id();
        let rx = broker.submit(request);
        let outcome = broker
            .submit_form_values(id, json!({"name": "Ada"}))
            .unwrap();
        assert_eq!(outcome, FormSpecOutcome::Accepted);
        assert!(matches!(
            rx.await.unwrap(),
            InteractionResponse::Submitted { .. }
        ));
    }

    #[tokio::test]
    async fn invalid_submission_keeps_request_pending() {
        let mut broker = InteractionBroker::new();
        let request = form_request(OperationId::new());
        let id = request.id();
        let _rx = broker.submit(request);
        let outcome = broker.submit_form_values(id, json!({})).unwrap();
        assert!(matches!(outcome, FormSpecOutcome::Invalid { .. }));
        assert!(broker.pending_request(id).is_some());
    }

    #[tokio::test]
    async fn termination_cancels_pending() {
        let mut broker = InteractionBroker::new();
        let operation = OperationId::new();
        let request = form_request(operation);
        let rx = broker.submit(request);
        broker.invalidate_operation(operation);
        assert!(matches!(rx.await.unwrap(), InteractionResponse::Cancelled));
    }

    #[tokio::test]
    async fn question_choice_enforced_without_freeform() {
        let mut broker = InteractionBroker::new();
        let id = InteractionId::new();
        let rx = broker.submit(InteractionRequest::Question {
            id,
            operation_id: OperationId::new(),
            prompt: "Pick".into(),
            choices: vec!["a".into(), "b".into()],
            allow_freeform: false,
        });
        assert!(broker.answer_question(id, "c".into()).is_err());
        broker.answer_question(id, "a".into()).unwrap();
        assert!(matches!(
            rx.await.unwrap(),
            InteractionResponse::Answered { answer } if answer == "a"
        ));
    }
}
