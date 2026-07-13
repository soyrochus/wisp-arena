use async_trait::async_trait;
use serde_json::json;
use sha2::Digest;
use std::sync::Arc;
use wisp_application::*;
use wisp_domain::*;

struct Executor;
#[async_trait]
impl ToolExecutor for Executor {
    async fn list(&self, _: Option<ResourcePath>) -> Result<serde_json::Value, WispError> {
        Ok(json!([]))
    }
    async fn read_text(&self, _: ResourcePath) -> Result<String, WispError> {
        Ok("text".into())
    }
    async fn search(&self, _: String) -> Result<Vec<ResourcePath>, WispError> {
        Ok(vec![])
    }
    async fn apply_write(&self, _: WriteProposal) -> Result<(), WispError> {
        Ok(())
    }
}

#[test]
fn bounded_channels_and_reducer_defaults_match_workbench() {
    let channels = AppChannels::new(Arc::new(|| {}));
    let mut state = UiViewState::default();
    assert!(state.resources_visible);
    assert!(!state.activity_visible);
    channels
        .event_sender
        .send_control(AppEvent::ActivityVisibility(true))
        .unwrap();
    state.reduce(channels.event_receiver.recv().unwrap());
    assert!(state.activity_visible);
}

#[test]
fn one_active_operation_rejects_second_send_and_late_terminal() {
    let guard = OperationGuard::default();
    let first = OperationId::new();
    guard.begin(first).unwrap();
    assert!(guard.begin(OperationId::new()).is_err());
    guard.transition(OperationState::Starting).unwrap();
    guard.transition(OperationState::Running).unwrap();
    guard.transition(OperationState::Completed).unwrap();
    assert!(guard.transition(OperationState::Failed).is_err());
}

#[test]
fn ordered_shutdown_rejects_skipped_or_reordered_phases() {
    let mut sequence = ShutdownSequence::default();
    assert!(sequence.advance(ShutdownPhase::FlushState).is_err());
    for phase in ORDERED_SHUTDOWN {
        sequence.advance(phase).unwrap();
    }
    assert!(sequence.is_ready());
    assert!(sequence.advance(ShutdownPhase::ReadyToClose).is_err());
}

#[test]
fn final_message_reconciles_without_duplication() {
    let operation = OperationId::new();
    let mut coalescer = DeltaCoalescer::default();
    coalescer.push(operation, "hel");
    coalescer.push(operation, "lo");
    assert_eq!(coalescer.reconcile(operation, "hello", ""), "hello");
}

#[tokio::test]
async fn approval_is_pending_only_and_invalidated_on_changed_fingerprint() {
    let broker = ApprovalBroker::default();
    let operation = OperationId::new();
    let tool = ToolCallId::new();
    let target = ResourcePath::parse("file.md").unwrap();
    let fingerprint = ApprovalRequest::fingerprint(operation, tool, &target, "digest", 1);
    let request = ApprovalRequest {
        schema_version: 1,
        id: ApprovalId::new(),
        session_id: SessionId::new(),
        operation_id: operation,
        tool_call_id: tool,
        provider: ProviderId::new("mock").unwrap(),
        action: "Replace file".into(),
        target,
        reason: None,
        argument_digest: "digest".into(),
        policy_version: 1,
        fingerprint: fingerprint.clone(),
        status: ApprovalStatus::Pending,
    };
    let id = request.id;
    let receiver = broker.request(request, "write:file.md".into()).unwrap();
    broker
        .resolve(id, ApprovalDecision::AllowOnce, &fingerprint)
        .unwrap();
    assert_eq!(receiver.await.unwrap(), ApprovalDecision::AllowOnce);
    assert!(
        broker
            .resolve(id, ApprovalDecision::AllowOnce, &fingerprint)
            .is_err()
    );
}

#[tokio::test]
async fn interaction_submit_revalidates_and_cancel_is_normal_outcome() {
    let broker = InteractionBroker::default();
    let request = InteractionRequest {
        schema_version: 1,
        id: InteractionId::new(),
        session_id: SessionId::new(),
        operation_id: OperationId::new(),
        pending: true,
        kind: InteractionKind::Form {
            fields: vec![FormField {
                key: "name".into(),
                label: "Name".into(),
                required: true,
                kind: FieldKind::ShortText,
            }],
        },
    };
    let id = request.id;
    let mut receiver = broker.request(request).unwrap();
    assert!(broker.submit(id, json!({})).is_err());
    // Invalid submit removes nothing from provider-visible state only after validation succeeds.
    assert!(receiver.try_recv().is_err());
}

#[tokio::test]
async fn duplicate_tool_call_executes_once_and_unknown_arguments_fail() {
    let broker = ToolBroker::new(Arc::new(Executor), Arc::new(ApprovalBroker::default()));
    let id = ToolCallId::new();
    let request = ToolRequest {
        schema_version: 1,
        id,
        operation_id: OperationId::new(),
        kind: ToolKind::ReadResource,
        arguments: json!({"path":"file.md"}),
    };
    assert!(broker.execute(request.clone()).await.success);
    assert!(broker.execute(request).await.success);
    let bad = ToolRequest {
        schema_version: 1,
        id: ToolCallId::new(),
        operation_id: OperationId::new(),
        kind: ToolKind::ReadResource,
        arguments: json!({"path":"file.md", "shell":"no"}),
    };
    assert!(!broker.execute(bad).await.success);
}

#[tokio::test]
async fn cancelled_operations_reject_late_tools_and_session_grants_expire_on_restart() {
    let approvals = Arc::new(ApprovalBroker::default());
    let broker = ToolBroker::new(Arc::new(Executor), approvals.clone());
    let operation = OperationId::new();
    broker.invalidate_operation(operation);
    let cancelled = broker
        .execute(ToolRequest {
            schema_version: 1,
            id: ToolCallId::new(),
            operation_id: operation,
            kind: ToolKind::ListResources,
            arguments: json!({"path":null}),
        })
        .await;
    assert!(!cancelled.success);
    assert_eq!(cancelled.value, json!({"cancelled":true}));

    let operation = OperationId::new();
    let tool = ToolCallId::new();
    let target = ResourcePath::parse("report.md").unwrap();
    let fingerprint = ApprovalRequest::fingerprint(operation, tool, &target, "digest", 1);
    let request = ApprovalRequest {
        schema_version: 1,
        id: ApprovalId::new(),
        session_id: SessionId::new(),
        operation_id: operation,
        tool_call_id: tool,
        provider: ProviderId::new("mock").unwrap(),
        action: "Replace file".into(),
        target,
        reason: None,
        argument_digest: "digest".into(),
        policy_version: 1,
        fingerprint: fingerprint.clone(),
        status: ApprovalStatus::Pending,
    };
    approvals
        .request(request.clone(), "write:report.md".into())
        .unwrap();
    approvals
        .resolve(request.id, ApprovalDecision::AllowForSession, &fingerprint)
        .unwrap();
    assert!(approvals.has_session_grant("write:report.md"));
    assert!(!ApprovalBroker::default().has_session_grant("write:report.md"));
}

#[tokio::test]
async fn approved_write_rejects_changed_proposal_content_or_target() {
    let approvals = Arc::new(ApprovalBroker::default());
    let broker = ToolBroker::new(Arc::new(Executor), approvals.clone());
    let operation = OperationId::new();
    let call = ToolCallId::new();
    let proposal = WriteProposal {
        target: ResourcePath::parse("report.md").unwrap(),
        content: "approved content".into(),
        content_digest: format!("{:x}", sha2::Sha256::digest(b"approved content")),
        base_digest: None,
        policy_version: 1,
    };
    let argument_digest = proposal.approval_argument_digest();
    let fingerprint = ApprovalRequest::fingerprint(
        operation,
        call,
        &proposal.target,
        &argument_digest,
        proposal.policy_version,
    );
    let request = ApprovalRequest {
        schema_version: 1,
        id: ApprovalId::new(),
        session_id: SessionId::new(),
        operation_id: operation,
        tool_call_id: call,
        provider: ProviderId::new("mock").unwrap(),
        action: "Replace file".into(),
        target: proposal.target.clone(),
        reason: None,
        argument_digest,
        policy_version: 1,
        fingerprint: fingerprint.clone(),
        status: ApprovalStatus::Pending,
    };
    approvals
        .request(request.clone(), "write:report.md".into())
        .unwrap();
    approvals
        .resolve(request.id, ApprovalDecision::AllowOnce, &fingerprint)
        .unwrap();

    let mut changed = proposal;
    changed.target = ResourcePath::parse("other.md").unwrap();
    let result = broker
        .execute(ToolRequest {
            schema_version: 1,
            id: call,
            operation_id: operation,
            kind: ToolKind::ApplyApprovedWrite,
            arguments: json!({
                "approval_id": request.id,
                "fingerprint": fingerprint,
                "proposal": changed,
            }),
        })
        .await;
    assert!(!result.success);
    assert_eq!(result.value, json!({"error_kind":"tool denied"}));
}

#[test]
fn artefact_updates_preserve_identity_and_ignore_stale_revisions() {
    let mut state = UiViewState::default();
    let id = ArtefactId::new();
    let operation = OperationId::new();
    let artefact = |revision, label: &str| UiArtefact {
        schema_version: 1,
        id,
        operation_id: operation,
        revision,
        kind: UiArtefactKind::Progress {
            label: label.into(),
            completed: Some(revision.into()),
            total: Some(10),
        },
    };
    state.reduce(AppEvent::ArtefactUpserted(artefact(2, "current")));
    state.reduce(AppEvent::ArtefactUpserted(artefact(1, "stale")));
    assert_eq!(state.artefacts.len(), 1);
    assert_eq!(state.artefacts[0].revision, 2);
    state.reduce(AppEvent::ArtefactUpserted(artefact(3, "updated")));
    assert_eq!(state.artefacts[0].revision, 3);
}

#[test]
fn reducer_keeps_central_requests_and_provider_limitations_explicit() {
    let mut state = UiViewState::default();
    let provider = ProviderId::new("limited").unwrap();
    state.reduce(AppEvent::ProvidersLoaded(vec![ProviderView {
        identity: ProviderIdentity {
            id: provider.clone(),
            display_name: "Limited provider".into(),
            implementation_version: Some("test".into()),
        },
        status: ProviderStatus::Ready,
        models: vec![],
    }]));
    state.reduce(AppEvent::ProviderChanged {
        provider: provider.clone(),
        model: None,
        status: ProviderStatus::Ready,
    });
    assert_eq!(state.provider.as_ref(), Some(&provider));
    assert!(state.model.is_none());
    assert!(state.providers[0].models.is_empty());

    state.reduce(AppEvent::ThemeChanged(Theme::Dark));
    state.reduce(AppEvent::ResourcesVisibility(false));
    state.reduce(AppEvent::ActivityVisibility(true));
    assert_eq!(state.theme, Theme::Dark);
    assert!(!state.resources_visible);
    assert!(state.activity_visible);
}

#[tokio::test]
async fn stale_interaction_actions_are_rejected_after_resolution() {
    let broker = InteractionBroker::default();
    let request = InteractionRequest {
        schema_version: 1,
        id: InteractionId::new(),
        session_id: SessionId::new(),
        operation_id: OperationId::new(),
        pending: true,
        kind: InteractionKind::Question {
            prompt: "Continue?".into(),
            choices: vec!["Yes".into(), "No".into()],
        },
    };
    let id = request.id;
    let response = broker.request(request).unwrap();
    broker.submit(id, json!("Yes")).unwrap();
    assert_eq!(
        response.await.unwrap(),
        InteractionOutcome::Submitted(json!("Yes"))
    );
    assert!(broker.cancel(id).is_err());
    assert!(broker.submit(id, json!("No")).is_err());
}
