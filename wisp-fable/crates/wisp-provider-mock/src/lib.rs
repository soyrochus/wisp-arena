//! Deterministic mock provider (tech spec §23, `WISP-TS-ARCH-005`).
//!
//! Implements the same contract as the real adapter, needs no network or
//! credentials, and drives every deterministic scenario the acceptance
//! tests rely on (`WISP-TS-TEST-001`). Scenarios are selected by message
//! prefix:
//!
//! | Prefix             | Scenario                                   |
//! |--------------------|--------------------------------------------|
//! | *(none)*           | successful streamed answer                 |
//! | `mock:delay`       | delayed streamed answer                    |
//! | `mock:error`       | provider error                             |
//! | `mock:approval`    | approval request, waits for the decision   |
//! | `mock:form`        | form interaction, waits for submission     |
//! | `mock:question`    | question interaction                       |
//! | `mock:tool`        | tool request, waits for the tool result    |
//! | `mock:unsupported` | unsupported artefact                       |
//! | `mock:malformed`   | malformed provider event (diagnostic path) |
//! | `mock:late`        | late events after cancellation             |
//! | `mock:slow`        | streams until cancelled (for AC-005)       |

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{mpsc, Mutex};

use wisp_application::{
    AgentEventSink, AgentProvider, AgentRequest, AgentSession, CreateProviderSession,
    OperationHandle, ResumeProviderSession,
};
use wisp_domain::{
    ActivityCategory, ActivityEntry, AgentEvent, ApprovalAction, ApprovalFingerprint,
    ApprovalId, ApprovalOutcome, ApprovalRequest, ArtefactId, ArtefactPayload, FormField,
    FormFieldKind, FormSpec, InteractionId, InteractionRequest, InteractionResponse,
    ModelDescriptor, ModelId, OperationId, ProviderCapabilities, ProviderId, ProviderIdentity,
    ProviderSessionRef, ProviderStatus, ResourcePath, SessionId, ToolCallId, ToolRequest,
    ToolResult, UiArtefact, WispError, WispErrorKind,
};

pub const MOCK_PROVIDER_ID: &str = "mock";

/// How long scripted scenarios wait for a decision/response before failing.
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(120);
/// Delay between streamed deltas — long enough to observe, short enough
/// for tests.
const STREAM_DELAY: Duration = Duration::from_millis(25);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scenario {
    Streamed,
    Delayed,
    Error,
    Approval,
    Form,
    Question,
    Tool,
    UnsupportedArtefact,
    MalformedEvent,
    LateEvents,
    Slow,
}

impl Scenario {
    fn from_text(text: &str) -> Self {
        let t = text.trim().to_lowercase();
        if t.starts_with("mock:delay") {
            Self::Delayed
        } else if t.starts_with("mock:error") {
            Self::Error
        } else if t.starts_with("mock:approval") {
            Self::Approval
        } else if t.starts_with("mock:form") {
            Self::Form
        } else if t.starts_with("mock:question") {
            Self::Question
        } else if t.starts_with("mock:tool") {
            Self::Tool
        } else if t.starts_with("mock:unsupported") {
            Self::UnsupportedArtefact
        } else if t.starts_with("mock:malformed") {
            Self::MalformedEvent
        } else if t.starts_with("mock:late") {
            Self::LateEvents
        } else if t.starts_with("mock:slow") {
            Self::Slow
        } else {
            Self::Streamed
        }
    }
}

/// Responses routed back into a running scripted operation.
#[derive(Debug)]
enum ScriptInput {
    Approval(ApprovalId, ApprovalOutcome),
    Interaction(InteractionId, InteractionResponse),
    Tool(ToolCallId, ToolResult),
    Cancel,
}

#[derive(Default)]
struct SessionShared {
    /// Input channels of running operations, keyed by operation.
    operations: HashMap<OperationId, mpsc::UnboundedSender<ScriptInput>>,
    /// Correlation of pending requests to their operation.
    approvals: HashMap<ApprovalId, OperationId>,
    interactions: HashMap<InteractionId, OperationId>,
    tools: HashMap<ToolCallId, OperationId>,
}

pub struct MockProvider {
    identity: ProviderIdentity,
}

impl Default for MockProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl MockProvider {
    #[must_use]
    pub fn new() -> Self {
        Self {
            identity: ProviderIdentity {
                id: ProviderId(MOCK_PROVIDER_ID.into()),
                display_name: "Mock Provider".into(),
                implementation_version: Some(env!("CARGO_PKG_VERSION").into()),
            },
        }
    }
}

#[async_trait::async_trait]
impl AgentProvider for MockProvider {
    fn identity(&self) -> ProviderIdentity {
        self.identity.clone()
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
            usage_reporting: false,
            image_attachments: false,
        }
    }

    async fn start(&self) -> Result<(), WispError> {
        Ok(())
    }

    async fn status(&self) -> ProviderStatus {
        ProviderStatus::Ready
    }

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, WispError> {
        Ok(vec![
            ModelDescriptor {
                id: ModelId("mock-standard".into()),
                display_label: Some("Mock Standard".into()),
                notes: None,
            },
            ModelDescriptor {
                id: ModelId("mock-fast".into()),
                display_label: Some("Mock Fast".into()),
                notes: None,
            },
        ])
    }

    async fn create_session(
        &self,
        request: CreateProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError> {
        Ok(Box::new(MockSession::new(
            self.identity.clone(),
            request.session_id,
            format!("mock-session-{}", request.session_id),
        )))
    }

    async fn resume_session(
        &self,
        request: ResumeProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError> {
        // Deterministic: resuming an id containing "invalid" fails so the
        // resume-fallback path is testable.
        if request.provider_session.opaque_id.contains("invalid") {
            return Err(WispError::new(
                WispErrorKind::ProviderUnavailable,
                "The stored mock session could not be resumed",
            ));
        }
        Ok(Box::new(MockSession::new(
            self.identity.clone(),
            request.session_id,
            request.provider_session.opaque_id,
        )))
    }

    async fn shutdown(&self) -> Result<(), WispError> {
        Ok(())
    }
}

pub struct MockSession {
    identity: ProviderIdentity,
    session_id: SessionId,
    opaque_id: String,
    shared: Arc<Mutex<SessionShared>>,
}

impl MockSession {
    fn new(identity: ProviderIdentity, session_id: SessionId, opaque_id: String) -> Self {
        Self {
            identity,
            session_id,
            opaque_id,
            shared: Arc::new(Mutex::new(SessionShared::default())),
        }
    }
}

#[async_trait::async_trait]
impl AgentSession for MockSession {
    fn provider_session_ref(&self) -> ProviderSessionRef {
        ProviderSessionRef {
            provider: self.identity.id.clone(),
            opaque_id: self.opaque_id.clone(),
        }
    }

    async fn start_operation(
        &self,
        request: AgentRequest,
        sink: AgentEventSink,
    ) -> Result<OperationHandle, WispError> {
        let scenario = Scenario::from_text(&request.text);
        let (input_tx, input_rx) = mpsc::unbounded_channel();
        {
            let mut shared = self.shared.lock().await;
            shared.operations.insert(request.operation_id, input_tx);
        }
        let script = Script {
            identity: self.identity.clone(),
            session_id: self.session_id,
            operation_id: request.operation_id,
            sink,
            input: input_rx,
            shared: Arc::clone(&self.shared),
        };
        tokio::spawn(script.run(scenario));
        Ok(OperationHandle {
            operation_id: request.operation_id,
        })
    }

    async fn cancel(&self, operation_id: OperationId) -> Result<(), WispError> {
        let shared = self.shared.lock().await;
        if let Some(tx) = shared.operations.get(&operation_id) {
            let _ = tx.send(ScriptInput::Cancel);
        }
        Ok(())
    }

    async fn respond_approval(
        &self,
        approval_id: ApprovalId,
        outcome: ApprovalOutcome,
    ) -> Result<(), WispError> {
        let shared = self.shared.lock().await;
        if let Some(op) = shared.approvals.get(&approval_id) {
            if let Some(tx) = shared.operations.get(op) {
                let _ = tx.send(ScriptInput::Approval(approval_id, outcome));
            }
        }
        Ok(())
    }

    async fn respond_interaction(
        &self,
        interaction_id: InteractionId,
        response: InteractionResponse,
    ) -> Result<(), WispError> {
        let shared = self.shared.lock().await;
        if let Some(op) = shared.interactions.get(&interaction_id) {
            if let Some(tx) = shared.operations.get(op) {
                let _ = tx.send(ScriptInput::Interaction(interaction_id, response));
            }
        }
        Ok(())
    }

    async fn respond_tool(
        &self,
        call_id: ToolCallId,
        result: ToolResult,
    ) -> Result<(), WispError> {
        let shared = self.shared.lock().await;
        if let Some(op) = shared.tools.get(&call_id) {
            if let Some(tx) = shared.operations.get(op) {
                let _ = tx.send(ScriptInput::Tool(call_id, result));
            }
        }
        Ok(())
    }

    async fn disconnect(&self) -> Result<(), WispError> {
        let mut shared = self.shared.lock().await;
        shared.operations.clear();
        Ok(())
    }
}

/// One scripted operation run.
struct Script {
    identity: ProviderIdentity,
    session_id: SessionId,
    operation_id: OperationId,
    sink: AgentEventSink,
    input: mpsc::UnboundedReceiver<ScriptInput>,
    shared: Arc<Mutex<SessionShared>>,
}

impl Script {
    async fn emit(&self, event: AgentEvent) -> bool {
        self.sink.send(event).await.is_ok()
    }

    /// Stream `text` in word chunks; returns false if cancelled mid-way.
    async fn stream_text(&mut self, text: &str) -> StreamOutcome {
        for word in text.split_inclusive(' ') {
            if let Ok(input) = self.input.try_recv() {
                if matches!(input, ScriptInput::Cancel) {
                    return StreamOutcome::Cancelled;
                }
            }
            if !self
                .emit(AgentEvent::TextDelta {
                    operation_id: self.operation_id,
                    text: word.to_owned(),
                })
                .await
            {
                return StreamOutcome::SinkClosed;
            }
            tokio::time::sleep(STREAM_DELAY).await;
        }
        StreamOutcome::Finished
    }

    async fn wait_for_input(&mut self) -> Option<ScriptInput> {
        tokio::time::timeout(RESPONSE_TIMEOUT, self.input.recv())
            .await
            .ok()
            .flatten()
    }

    async fn finish(&mut self, content: &str) {
        self.emit(AgentEvent::MessageCompleted {
            operation_id: self.operation_id,
            content: content.to_owned(),
        })
        .await;
        self.emit(AgentEvent::Completed {
            operation_id: self.operation_id,
        })
        .await;
    }

    async fn cancelled(&mut self) {
        self.emit(AgentEvent::Cancelled {
            operation_id: self.operation_id,
        })
        .await;
    }

    async fn run(mut self, scenario: Scenario) {
        match scenario {
            Scenario::Streamed => self.run_streamed(None).await,
            Scenario::Delayed => self.run_streamed(Some(Duration::from_millis(1500))).await,
            Scenario::Error => {
                self.emit(AgentEvent::Failed {
                    operation_id: self.operation_id,
                    error: WispError::new(
                        WispErrorKind::ProviderProtocol,
                        "The mock provider failed on purpose",
                    )
                    .with_next_action("Try again, or pick a different scenario")
                    .with_diagnostic_code("MOCK-ERR"),
                })
                .await;
            }
            Scenario::Approval => self.run_approval().await,
            Scenario::Form => self.run_form().await,
            Scenario::Question => self.run_question().await,
            Scenario::Tool => self.run_tool().await,
            Scenario::UnsupportedArtefact => {
                self.emit(AgentEvent::ArtefactProduced {
                    operation_id: self.operation_id,
                    artefact: UiArtefact {
                        id: ArtefactId::new(),
                        operation_id: self.operation_id,
                        title: Some("Interactive 3D scene".into()),
                        payload: ArtefactPayload::Unsupported {
                            declared_kind: "x-mock/3d-scene".into(),
                            diagnostic: "The mock provider declared an artefact type WISP \
                                         does not support"
                                .into(),
                        },
                    },
                })
                .await;
                self.finish("I produced an artefact WISP cannot render; a fallback card is shown instead.")
                    .await;
            }
            Scenario::MalformedEvent => {
                // Mirrors what the adapter does with an unparseable wire
                // event: a redacted diagnostic, no state change.
                self.emit(AgentEvent::ActivityReported {
                    operation_id: self.operation_id,
                    entry: ActivityEntry::warning(
                        ActivityCategory::Diagnostic,
                        "A malformed provider event was received and ignored",
                    )
                    .with_session(self.session_id)
                    .with_operation(self.operation_id)
                    .with_provider(self.identity.id.clone()),
                })
                .await;
                self.finish("A malformed event was recorded as a diagnostic; the operation continued safely.")
                    .await;
            }
            Scenario::LateEvents => self.run_late_events().await,
            Scenario::Slow => self.run_slow().await,
        }
        let mut shared = self.shared.lock().await;
        shared.operations.remove(&self.operation_id);
    }

    async fn run_streamed(&mut self, delay: Option<Duration>) {
        if let Some(delay) = delay {
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                Some(ScriptInput::Cancel) = self.input.recv() => {
                    self.cancelled().await;
                    return;
                }
            }
        }
        let text = "Here is a deterministic mock answer. It streams word by word so the \
                    interface can show incremental output, and it completes with a final \
                    message that matches the accumulated deltas exactly.";
        match self.stream_text(text).await {
            StreamOutcome::Finished => self.finish(text).await,
            StreamOutcome::Cancelled => self.cancelled().await,
            StreamOutcome::SinkClosed => {}
        }
    }

    async fn run_slow(&mut self) {
        // Streams indefinitely until cancelled; used by cancellation tests.
        let mut counter = 0u32;
        loop {
            if let Ok(ScriptInput::Cancel) = self.input.try_recv() {
                self.cancelled().await;
                return;
            }
            counter += 1;
            if !self
                .emit(AgentEvent::TextDelta {
                    operation_id: self.operation_id,
                    text: format!("chunk-{counter} "),
                })
                .await
            {
                return;
            }
            tokio::time::sleep(STREAM_DELAY).await;
        }
    }

    async fn run_late_events(&mut self) {
        // Stream, then wait for the cancel (it may already have arrived
        // during streaming), acknowledge it, and misbehave with a late
        // delta that the application must discard as a diagnostic.
        let outcome = self.stream_text("Streaming until cancellation arrives… ").await;
        if !matches!(outcome, StreamOutcome::Cancelled) {
            loop {
                match self.wait_for_input().await {
                    Some(ScriptInput::Cancel) => break,
                    Some(_) => continue,
                    None => {
                        self.finish("No cancellation arrived; completing normally.").await;
                        return;
                    }
                }
            }
        }
        self.cancelled().await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.emit(AgentEvent::TextDelta {
            operation_id: self.operation_id,
            text: "this delta is late and must be ignored".into(),
        })
        .await;
        self.emit(AgentEvent::Completed {
            operation_id: self.operation_id,
        })
        .await;
    }

    async fn run_approval(&mut self) {
        let target = ResourcePath::parse("mock-output.txt").expect("static path");
        let content = b"Content proposed by the mock provider.\n";
        let content_sha256 = {
            // Cheap stand-in hash (the mock has no sha2 dependency): the
            // approval broker treats it as an opaque string.
            format!("mock-{:016x}", content.len() as u64 * 31)
        };
        let approval_id = ApprovalId::new();
        let action = ApprovalAction::WriteFile {
            content_sha256: content_sha256.clone(),
        };
        let fingerprint = ApprovalFingerprint::compute(
            self.operation_id,
            "wisp_apply_approved_write",
            Some(&target),
            &action,
        );
        {
            let mut shared = self.shared.lock().await;
            shared.approvals.insert(approval_id, self.operation_id);
        }
        self.emit(AgentEvent::ApprovalRequired {
            operation_id: self.operation_id,
            request: ApprovalRequest {
                id: approval_id,
                session_id: self.session_id,
                operation_id: self.operation_id,
                provider: self.identity.clone(),
                action,
                target: Some(target),
                summary: "Create the file 'mock-output.txt' in the workspace".into(),
                reason: Some("The scripted scenario wants to demonstrate approvals".into()),
                fingerprint,
                created_at: time::OffsetDateTime::now_utc(),
            },
        })
        .await;
        loop {
            match self.wait_for_input().await {
                Some(ScriptInput::Approval(id, outcome)) if id == approval_id => {
                    match outcome {
                        ApprovalOutcome::Approved => {
                            self.finish("Thank you — the write was approved.").await;
                        }
                        ApprovalOutcome::Rejected => {
                            // A rejection is a normal outcome (AC-007).
                            self.finish(
                                "Understood — the change was not applied because you rejected it.",
                            )
                            .await;
                        }
                        ApprovalOutcome::Invalidated => self.cancelled().await,
                    }
                    break;
                }
                Some(ScriptInput::Cancel) => {
                    self.cancelled().await;
                    break;
                }
                Some(_) => continue,
                None => {
                    self.emit(AgentEvent::Failed {
                        operation_id: self.operation_id,
                        error: WispError::new(
                            WispErrorKind::InteractionCancelled,
                            "No approval decision arrived in time",
                        ),
                    })
                    .await;
                    break;
                }
            }
        }
        let mut shared = self.shared.lock().await;
        shared.approvals.remove(&approval_id);
    }

    async fn run_form(&mut self) {
        let interaction_id = InteractionId::new();
        {
            let mut shared = self.shared.lock().await;
            shared.interactions.insert(interaction_id, self.operation_id);
        }
        self.emit(AgentEvent::InteractionRequired {
            operation_id: self.operation_id,
            request: InteractionRequest::Form {
                id: interaction_id,
                operation_id: self.operation_id,
                spec: FormSpec {
                    title: "Report preferences".into(),
                    description: Some("The mock scenario needs a few details.".into()),
                    fields: vec![
                        FormField {
                            key: "title".into(),
                            label: "Report title".into(),
                            kind: FormFieldKind::Text,
                            required: true,
                            help: None,
                        },
                        FormField {
                            key: "sections".into(),
                            label: "Number of sections".into(),
                            kind: FormFieldKind::Integer,
                            required: false,
                            help: Some("Between 1 and 9".into()),
                        },
                        FormField {
                            key: "tone".into(),
                            label: "Tone".into(),
                            kind: FormFieldKind::SingleChoice {
                                options: vec!["formal".into(), "friendly".into()],
                            },
                            required: true,
                            help: None,
                        },
                    ],
                },
            },
        })
        .await;
        loop {
            match self.wait_for_input().await {
                Some(ScriptInput::Interaction(id, response)) if id == interaction_id => {
                    match response {
                        InteractionResponse::Submitted { values } => {
                            self.finish(&format!(
                                "Received your form values: {values}. The mock scenario is complete."
                            ))
                            .await;
                        }
                        InteractionResponse::Cancelled => {
                            self.finish("The form was cancelled; nothing else to do.").await;
                        }
                        InteractionResponse::Answered { answer } => {
                            self.finish(&format!("Received answer: {answer}")).await;
                        }
                        InteractionResponse::Unsupported { .. } => {
                            self.finish("The form could not be shown.").await;
                        }
                    }
                    break;
                }
                Some(ScriptInput::Cancel) => {
                    self.cancelled().await;
                    break;
                }
                Some(_) => continue,
                None => {
                    self.emit(AgentEvent::Failed {
                        operation_id: self.operation_id,
                        error: WispError::new(
                            WispErrorKind::InteractionCancelled,
                            "No form response arrived in time",
                        ),
                    })
                    .await;
                    break;
                }
            }
        }
        let mut shared = self.shared.lock().await;
        shared.interactions.remove(&interaction_id);
    }

    async fn run_question(&mut self) {
        let interaction_id = InteractionId::new();
        {
            let mut shared = self.shared.lock().await;
            shared.interactions.insert(interaction_id, self.operation_id);
        }
        self.emit(AgentEvent::InteractionRequired {
            operation_id: self.operation_id,
            request: InteractionRequest::Question {
                id: interaction_id,
                operation_id: self.operation_id,
                prompt: "Which format would you like?".into(),
                choices: vec!["Markdown".into(), "Plain text".into()],
                allow_freeform: true,
            },
        })
        .await;
        match self.wait_for_input().await {
            Some(ScriptInput::Interaction(id, InteractionResponse::Answered { answer }))
                if id == interaction_id =>
            {
                self.finish(&format!("You chose: {answer}.")).await;
            }
            Some(ScriptInput::Cancel) | Some(ScriptInput::Interaction(_, InteractionResponse::Cancelled)) => {
                self.cancelled().await;
            }
            _ => {
                self.finish("The question was not answered; continuing without it.").await;
            }
        }
        let mut shared = self.shared.lock().await;
        shared.interactions.remove(&interaction_id);
    }

    async fn run_tool(&mut self) {
        let call_id = ToolCallId::new();
        {
            let mut shared = self.shared.lock().await;
            shared.tools.insert(call_id, self.operation_id);
        }
        self.emit(AgentEvent::ToolRequested {
            operation_id: self.operation_id,
            request: ToolRequest {
                call_id,
                provider_call_id: format!("mock-call-{call_id}"),
                operation_id: self.operation_id,
                tool_name: "wisp_list_resources".into(),
                arguments: serde_json::json!({ "directory": "" }),
            },
        })
        .await;
        match self.wait_for_input().await {
            Some(ScriptInput::Tool(id, result)) if id == call_id => {
                let summary = match result {
                    ToolResult::Success { payload } => format!(
                        "The tool call succeeded. Result preview: {}",
                        truncate(&payload.to_string(), 300)
                    ),
                    ToolResult::Failure { error } => format!(
                        "The tool call failed in a structured way: {} ({})",
                        error.message, error.code
                    ),
                };
                self.finish(&summary).await;
            }
            Some(ScriptInput::Cancel) => self.cancelled().await,
            _ => {
                self.finish("No tool result arrived; completing without it.").await;
            }
        }
        let mut shared = self.shared.lock().await;
        shared.tools.remove(&call_id);
    }
}

enum StreamOutcome {
    Finished,
    Cancelled,
    SinkClosed,
}

fn truncate(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn drive(text: &str) -> (Vec<AgentEvent>, Box<dyn AgentSession>) {
        let provider = MockProvider::new();
        let session = provider
            .create_session(CreateProviderSession {
                session_id: SessionId::new(),
                model: None,
            })
            .await
            .unwrap();
        let (tx, mut rx) = mpsc::channel(256);
        let operation_id = OperationId::new();
        session
            .start_operation(
                AgentRequest {
                    operation_id,
                    session_id: SessionId::new(),
                    text: text.into(),
                    context: Vec::new(),
                    model: None,
                },
                tx,
            )
            .await
            .unwrap();
        let mut events = Vec::new();
        while let Some(event) = rx.recv().await {
            let done = event.is_terminal();
            events.push(event);
            if done {
                break;
            }
        }
        (events, session)
    }

    #[tokio::test]
    async fn streamed_answer_completes_without_duplicates() {
        let (events, _session) = drive("hello").await;
        let deltas: String = events
            .iter()
            .filter_map(|e| match e {
                AgentEvent::TextDelta { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        let completed = events.iter().find_map(|e| match e {
            AgentEvent::MessageCompleted { content, .. } => Some(content.clone()),
            _ => None,
        });
        assert_eq!(Some(deltas), completed, "final content equals accumulated deltas");
        assert!(matches!(events.last(), Some(AgentEvent::Completed { .. })));
    }

    #[tokio::test]
    async fn error_scenario_fails_typed() {
        let (events, _session) = drive("mock:error").await;
        assert!(matches!(
            events.last(),
            Some(AgentEvent::Failed { error, .. }) if error.kind == WispErrorKind::ProviderProtocol
        ));
    }

    #[tokio::test]
    async fn no_network_or_credentials_needed() {
        // WISP-TS-AC-ARCH-002: the provider works with nothing external.
        let provider = MockProvider::new();
        provider.start().await.unwrap();
        assert_eq!(provider.status().await, ProviderStatus::Ready);
        assert_eq!(provider.list_models().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn approval_rejection_is_normal_outcome() {
        let provider = MockProvider::new();
        let session = provider
            .create_session(CreateProviderSession {
                session_id: SessionId::new(),
                model: None,
            })
            .await
            .unwrap();
        let (tx, mut rx) = mpsc::channel(256);
        let operation_id = OperationId::new();
        session
            .start_operation(
                AgentRequest {
                    operation_id,
                    session_id: SessionId::new(),
                    text: "mock:approval".into(),
                    context: Vec::new(),
                    model: None,
                },
                tx,
            )
            .await
            .unwrap();
        let mut completed_content = None;
        while let Some(event) = rx.recv().await {
            match event {
                AgentEvent::ApprovalRequired { request, .. } => {
                    session
                        .respond_approval(request.id, ApprovalOutcome::Rejected)
                        .await
                        .unwrap();
                }
                AgentEvent::MessageCompleted { content, .. } => {
                    completed_content = Some(content);
                }
                AgentEvent::Completed { .. } => break,
                AgentEvent::Failed { error, .. } => panic!("must not fail: {error}"),
                _ => {}
            }
        }
        assert!(completed_content.unwrap().contains("rejected"));
    }

    #[tokio::test]
    async fn cancellation_yields_cancelled_and_then_late_events() {
        let provider = MockProvider::new();
        let session = provider
            .create_session(CreateProviderSession {
                session_id: SessionId::new(),
                model: None,
            })
            .await
            .unwrap();
        let (tx, mut rx) = mpsc::channel(256);
        let operation_id = OperationId::new();
        session
            .start_operation(
                AgentRequest {
                    operation_id,
                    session_id: SessionId::new(),
                    text: "mock:late".into(),
                    context: Vec::new(),
                    model: None,
                },
                tx,
            )
            .await
            .unwrap();
        session.cancel(operation_id).await.unwrap();
        let mut saw_cancelled = false;
        let mut late_after_cancel = 0;
        while let Some(event) =
            tokio::time::timeout(Duration::from_secs(5), rx.recv()).await.ok().flatten()
        {
            match event {
                AgentEvent::Cancelled { .. } => saw_cancelled = true,
                _ if saw_cancelled => late_after_cancel += 1,
                _ => {}
            }
        }
        assert!(saw_cancelled);
        assert!(late_after_cancel >= 1, "late events must arrive for discard tests");
    }
}
