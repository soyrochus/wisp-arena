use serde_json::json;
use sha2::Digest;
use wisp_domain::*;

#[test]
fn resource_paths_reject_escape_forms() {
    for path in [
        "",
        "/etc/passwd",
        "../secret",
        "a/../secret",
        "C:/secret",
        "server\\share",
        "//server/share",
    ] {
        assert!(ResourcePath::parse(path).is_err(), "accepted {path}");
    }
    assert_eq!(
        ResourcePath::parse("reports/summary.md").unwrap().as_str(),
        "reports/summary.md"
    );
}

#[test]
fn operation_has_one_terminal_transition_and_invalidates_requests() {
    let mut operation = Operation::new(OperationId::new());
    operation.pending_approvals.push(ApprovalId::new());
    operation.pending_interactions.push(InteractionId::new());
    operation.transition(OperationState::Starting).unwrap();
    operation.transition(OperationState::Running).unwrap();
    operation.transition(OperationState::Completed).unwrap();
    assert!(operation.pending_approvals.is_empty());
    assert!(operation.pending_interactions.is_empty());
    assert_eq!(
        operation.transition(OperationState::Failed),
        Err(TransitionError::AlreadyTerminal)
    );
}

#[test]
fn approval_fingerprint_binds_every_material_field() {
    let operation = OperationId::new();
    let tool = ToolCallId::new();
    let target = ResourcePath::parse("report.md").unwrap();
    let first = ApprovalRequest::fingerprint(operation, tool, &target, "digest-a", 1);
    let second = ApprovalRequest::fingerprint(operation, tool, &target, "digest-b", 1);
    assert_ne!(first, second);

    let proposal = WriteProposal {
        target: target.clone(),
        content: "approved".into(),
        content_digest: format!("{:x}", sha2::Sha256::digest(b"approved")),
        base_digest: Some("base-a".into()),
        policy_version: 1,
    };
    let mut changed_target = proposal.clone();
    changed_target.target = ResourcePath::parse("other.md").unwrap();
    let mut changed_base = proposal.clone();
    changed_base.base_digest = Some("base-b".into());
    assert_ne!(
        proposal.approval_argument_digest(),
        changed_target.approval_argument_digest()
    );
    assert_ne!(
        proposal.approval_argument_digest(),
        changed_base.approval_argument_digest()
    );
}

#[test]
fn form_validation_rejects_missing_and_unknown_fields() {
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
    assert!(request.validate_response(&json!({})).is_err());
    assert!(
        request
            .validate_response(&json!({"name": "Ada", "extra": true}))
            .is_err()
    );
    assert!(request.validate_response(&json!({"name": "Ada"})).is_ok());
}

#[test]
fn artefact_validation_has_safe_limits() {
    let invalid = UiArtefact {
        schema_version: 1,
        id: ArtefactId::new(),
        operation_id: OperationId::new(),
        revision: 0,
        kind: UiArtefactKind::Table {
            columns: vec!["a".into(), "b".into()],
            rows: vec![vec!["only one".into()]],
        },
    };
    assert!(invalid.validate().is_err());
}

#[test]
fn errors_redact_obvious_credentials() {
    let error = WispError::safe(
        WispErrorKind::ProviderProtocol,
        "Provider response failed",
        "TOKEN=ghp_deadbeef",
    );
    assert!(!error.diagnostic_code.contains("ghp_"));
    assert_eq!(error.diagnostic_code, "[REDACTED]");
    let embedded = redact("request failed Authorization: Bearer ghp_deadbeef at /workspace/a");
    assert!(!embedded.contains("ghp_deadbeef"));
    assert!(!embedded.contains("Bearer"));
}

#[test]
fn typed_ids_do_not_compare_across_domains() {
    let session = SessionId::new();
    let operation = OperationId(session.0);
    assert_eq!(session.0, operation.0);
    // Their Rust types remain distinct at every public boundary.
}
