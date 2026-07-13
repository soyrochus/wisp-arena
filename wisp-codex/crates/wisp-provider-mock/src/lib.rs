//! Deterministic no-network provider for acceptance tests.

use async_trait::async_trait;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::time::sleep;
use wisp_domain::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MockScenario {
    Stream,
    Delay,
    Failure,
    Approval,
    Form,
    Tool,
    UnsupportedArtefact,
    MalformedEvent,
    LateEvent,
}

pub struct MockProvider {
    scenario: Mutex<MockScenario>,
    status: Mutex<ProviderStatus>,
}
impl MockProvider {
    pub fn new(scenario: MockScenario) -> Self {
        Self {
            scenario: Mutex::new(scenario),
            status: Mutex::new(ProviderStatus::Unavailable),
        }
    }
    pub fn set_scenario(&self, scenario: MockScenario) {
        *self.scenario.lock().expect("scenario poisoned") = scenario;
    }
}

#[async_trait]
impl AgentProvider for MockProvider {
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity {
            id: ProviderId::new("wisp-mock").expect("static ID"),
            display_name: "WISP Mock".into(),
            implementation_version: Some(env!("CARGO_PKG_VERSION").into()),
        }
    }
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            streaming: true,
            cancellation: true,
            model_discovery: true,
            session_resume: true,
            tool_calls: true,
            structured_elicitation: true,
            freeform_user_input: true,
            usage_reporting: true,
            image_attachments: false,
        }
    }
    async fn start(&self) -> Result<(), WispError> {
        *self.status.lock().expect("status poisoned") = ProviderStatus::Ready;
        Ok(())
    }
    async fn status(&self) -> ProviderStatus {
        self.status.lock().expect("status poisoned").clone()
    }
    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, WispError> {
        Ok(vec![ModelDescriptor {
            id: ModelId::new("mock-deterministic").expect("static ID"),
            display_name: "Deterministic mock".into(),
            is_default: true,
        }])
    }
    async fn create_session(
        &self,
        _: CreateProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError> {
        Ok(Box::new(MockSession::new(
            *self.scenario.lock().expect("scenario poisoned"),
        )))
    }
    async fn resume_session(
        &self,
        _: ResumeProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError> {
        Ok(Box::new(MockSession::new(
            *self.scenario.lock().expect("scenario poisoned"),
        )))
    }
    async fn shutdown(&self) -> Result<(), WispError> {
        *self.status.lock().expect("status poisoned") = ProviderStatus::Unavailable;
        Ok(())
    }
}

struct MockSession {
    reference: ProviderSessionRef,
    scenario: MockScenario,
    cancellations: Arc<Mutex<HashMap<OperationId, Arc<AtomicBool>>>>,
}
impl MockSession {
    fn new(scenario: MockScenario) -> Self {
        Self {
            reference: ProviderSessionRef {
                provider: ProviderId::new("wisp-mock").expect("static ID"),
                opaque_id: format!("mock-{}", uuid::Uuid::new_v4()),
            },
            scenario,
            cancellations: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl AgentSession for MockSession {
    fn provider_session_ref(&self) -> ProviderSessionRef {
        self.reference.clone()
    }
    async fn start_operation(
        &self,
        request: AgentRequest,
        sink: AgentEventSink,
    ) -> Result<OperationHandle, WispError> {
        let cancelled = Arc::new(AtomicBool::new(false));
        self.cancellations
            .lock()
            .expect("cancellation map poisoned")
            .insert(request.operation_id, cancelled.clone());
        let scenario = self.scenario;
        let operation = request.operation_id;
        tokio::spawn(async move {
            run_scenario(scenario, operation, cancelled, sink).await;
        });
        Ok(OperationHandle {
            operation_id: operation,
        })
    }
    async fn cancel(&self, operation_id: OperationId) -> Result<(), WispError> {
        if let Some(flag) = self
            .cancellations
            .lock()
            .expect("cancellation map poisoned")
            .get(&operation_id)
        {
            flag.store(true, Ordering::Release);
        }
        Ok(())
    }
    async fn disconnect(&self) -> Result<(), WispError> {
        for flag in self
            .cancellations
            .lock()
            .expect("cancellation map poisoned")
            .values()
        {
            flag.store(true, Ordering::Release);
        }
        Ok(())
    }
}

async fn run_scenario(
    scenario: MockScenario,
    operation: OperationId,
    cancelled: Arc<AtomicBool>,
    sink: AgentEventSink,
) {
    let emit = |event| sink(event);
    match scenario {
        MockScenario::Stream => {
            for delta in ["A deterministic ", "streamed response."] {
                if cancelled.load(Ordering::Acquire) {
                    emit(AgentEvent::Cancelled {
                        operation_id: operation,
                    });
                    return;
                }
                emit(AgentEvent::TextDelta {
                    operation_id: operation,
                    text: delta.into(),
                });
                sleep(Duration::from_millis(5)).await;
            }
            emit(AgentEvent::MessageCompleted {
                operation_id: operation,
                content: "A deterministic streamed response.".into(),
            });
            emit(AgentEvent::Completed {
                operation_id: operation,
            });
        }
        MockScenario::Delay => {
            sleep(Duration::from_millis(100)).await;
            if cancelled.load(Ordering::Acquire) {
                emit(AgentEvent::Cancelled {
                    operation_id: operation,
                });
            } else {
                emit(AgentEvent::MessageCompleted {
                    operation_id: operation,
                    content: "Delayed response".into(),
                });
                emit(AgentEvent::Completed {
                    operation_id: operation,
                });
            }
        }
        MockScenario::Failure => emit(AgentEvent::Failed {
            operation_id: operation,
            error: WispError::safe(
                WispErrorKind::ProviderUnavailable,
                "The mock provider failed as requested.",
                "mock-failure",
            ),
        }),
        MockScenario::Approval => {
            let tool = ToolCallId::new();
            let target = ResourcePath::parse("reports/summary.md").expect("static path");
            let fingerprint =
                ApprovalRequest::fingerprint(operation, tool, &target, "mock-digest", 1);
            emit(AgentEvent::ApprovalRequired {
                operation_id: operation,
                request: ApprovalRequest {
                    schema_version: 1,
                    id: ApprovalId::new(),
                    session_id: SessionId::new(),
                    operation_id: operation,
                    tool_call_id: tool,
                    provider: ProviderId::new("wisp-mock").expect("static ID"),
                    action: "Replace a workspace file".into(),
                    target,
                    reason: Some("Exercise approval handling".into()),
                    argument_digest: "mock-digest".into(),
                    policy_version: 1,
                    fingerprint,
                    status: ApprovalStatus::Pending,
                },
            });
        }
        MockScenario::Form => emit(AgentEvent::InteractionRequired {
            operation_id: operation,
            request: InteractionRequest {
                schema_version: 1,
                id: InteractionId::new(),
                session_id: SessionId::new(),
                operation_id: operation,
                pending: true,
                kind: InteractionKind::Form {
                    fields: vec![FormField {
                        key: "summary".into(),
                        label: "Summary".into(),
                        required: true,
                        kind: FieldKind::LongText,
                    }],
                },
            },
        }),
        MockScenario::Tool => emit(AgentEvent::ToolRequested {
            operation_id: operation,
            request: ToolRequest {
                schema_version: 1,
                id: ToolCallId::new(),
                operation_id: operation,
                kind: ToolKind::ListResources,
                arguments: serde_json::json!({"path": null}),
            },
        }),
        MockScenario::UnsupportedArtefact => emit(AgentEvent::ArtefactProduced {
            operation_id: operation,
            artefact: UiArtefact {
                schema_version: 1,
                id: ArtefactId::new(),
                operation_id: operation,
                revision: 0,
                kind: UiArtefactKind::Unsupported {
                    title: "Unsupported mock artefact".into(),
                    safe_description: "This content is preserved as inert text.".into(),
                },
            },
        }),
        MockScenario::MalformedEvent => emit(AgentEvent::Failed {
            operation_id: operation,
            error: WispError::safe(
                WispErrorKind::InvalidProviderEvent,
                "The provider returned unsupported data.",
                "mock-malformed-event",
            ),
        }),
        MockScenario::LateEvent => {
            emit(AgentEvent::Completed {
                operation_id: operation,
            });
            sleep(Duration::from_millis(5)).await;
            emit(AgentEvent::TextDelta {
                operation_id: operation,
                text: "late and ignorable".into(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    async fn events(scenario: MockScenario) -> Vec<AgentEvent> {
        let provider = MockProvider::new(scenario);
        provider.start().await.unwrap();
        let session = provider
            .create_session(CreateProviderSession {
                session_id: SessionId::new(),
                model: None,
                system_instructions: String::new(),
            })
            .await
            .unwrap();
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let sink: AgentEventSink = Arc::new(move |event| {
            let _ = sender.send(event);
        });
        let operation = OperationId::new();
        session
            .start_operation(
                AgentRequest {
                    session_id: SessionId::new(),
                    operation_id: operation,
                    model: None,
                    text: "test".into(),
                    selected_resources: vec![],
                },
                sink,
            )
            .await
            .unwrap();
        sleep(Duration::from_millis(130)).await;
        let mut events = Vec::new();
        while let Ok(event) = receiver.try_recv() {
            events.push(event);
        }
        events
    }

    #[tokio::test]
    async fn stream_is_deterministic_and_reconciled() {
        let events = events(MockScenario::Stream).await;
        assert!(matches!(events.last(), Some(AgentEvent::Completed { .. })));
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, AgentEvent::TextDelta { .. }))
                .count(),
            2
        );
    }
    #[tokio::test]
    async fn all_callback_scenarios_are_no_network() {
        for scenario in [
            MockScenario::Failure,
            MockScenario::Approval,
            MockScenario::Form,
            MockScenario::Tool,
            MockScenario::UnsupportedArtefact,
            MockScenario::MalformedEvent,
            MockScenario::LateEvent,
        ] {
            assert!(!events(scenario).await.is_empty());
        }
    }

    #[tokio::test]
    async fn cancellation_and_shutdown_are_local_and_bounded() {
        let provider = MockProvider::new(MockScenario::Delay);
        provider.start().await.unwrap();
        let session = provider
            .create_session(CreateProviderSession {
                session_id: SessionId::new(),
                model: None,
                system_instructions: String::new(),
            })
            .await
            .unwrap();
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let sink: AgentEventSink = Arc::new(move |event| {
            let _ = sender.send(event);
        });
        let operation = OperationId::new();
        session
            .start_operation(
                AgentRequest {
                    session_id: SessionId::new(),
                    operation_id: operation,
                    model: None,
                    text: "cancel".into(),
                    selected_resources: vec![],
                },
                sink,
            )
            .await
            .unwrap();
        session.cancel(operation).await.unwrap();
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if matches!(receiver.recv().await, Some(AgentEvent::Cancelled { .. })) {
                    break;
                }
            }
        })
        .await
        .unwrap();
        session.disconnect().await.unwrap();
        provider.shutdown().await.unwrap();
        assert_eq!(provider.status().await, ProviderStatus::Unavailable);
    }
}
