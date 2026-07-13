use serde::{Deserialize, Serialize};
use std::fs;
use tempfile::tempdir;
use time::OffsetDateTime;
use wisp_domain::*;
use wisp_persistence::*;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct Record {
    id: String,
    value: u32,
}

fn session(workspace_id: WorkspaceId) -> SessionRecord {
    SessionRecord {
        schema_version: 1,
        id: SessionId::new(),
        workspace_id,
        title: "Session".into(),
        provider: ProviderId::new("mock").unwrap(),
        model: None,
        messages: vec![],
        artefacts: vec![],
        updated_at: OffsetDateTime::now_utc(),
    }
}

#[test]
fn atomic_json_roundtrip_and_future_version_rejection() {
    let root = tempdir().unwrap();
    let path = root.path().join("settings.json");
    atomic_json_replace(&path, &Settings::default()).unwrap();
    let loaded: Settings = load_versioned_json(&path).unwrap();
    assert_eq!(loaded, Settings::default());
    fs::write(&path, r#"{"schema_version":999}"#).unwrap();
    assert!(matches!(
        load_versioned_json::<Settings>(&path),
        Err(PersistenceError::UnsupportedVersion { .. })
    ));
}

#[test]
fn atomic_failure_preserves_previous_record_and_v0_migrates() {
    let root = tempdir().unwrap();
    let path = root.path().join("settings.json");
    atomic_json_replace(&path, &Settings::default()).unwrap();
    let original = fs::read(&path).unwrap();
    let impossible = root.path().join("not-a-directory");
    fs::write(&impossible, "occupied").unwrap();
    assert!(atomic_json_replace(&impossible.join("settings.json"), &Settings::default()).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);

    let mut old = serde_json::to_value(Settings::default()).unwrap();
    old.as_object_mut().unwrap().remove("schema_version");
    fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
    assert_eq!(
        load_versioned_json::<Settings>(&path)
            .unwrap()
            .schema_version,
        1
    );
}

#[test]
fn jsonl_replay_deduplicates_and_ignores_only_incomplete_tail() {
    let root = tempdir().unwrap();
    let path = root.path().join("records.jsonl");
    append_jsonl(
        &path,
        &Record {
            id: "one".into(),
            value: 1,
        },
    )
    .unwrap();
    append_jsonl(
        &path,
        &Record {
            id: "one".into(),
            value: 2,
        },
    )
    .unwrap();
    OpenOptionsExt::append_raw(&path, br#"{"id":"two""#);
    let (records, recovery) = read_jsonl::<Record>(&path).unwrap();
    assert_eq!(
        records,
        vec![Record {
            id: "one".into(),
            value: 1
        }]
    );
    assert_eq!(recovery.duplicate_ids_ignored, 1);
    assert!(recovery.incomplete_tail_ignored);
}

struct OpenOptionsExt;
impl OpenOptionsExt {
    fn append_raw(path: &std::path::Path, bytes: &[u8]) {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
        file.write_all(bytes).unwrap();
    }
}

#[tokio::test]
async fn canonical_history_and_provider_metadata_roundtrip_without_tokens() {
    let root = tempdir().unwrap();
    let store = SessionStore::new(AppPaths::under(root.path())).unwrap();
    let workspace = WorkspaceId::new();
    let session_record = session(workspace);
    store.create_session(&session_record).unwrap();
    let message = MessageRecord {
        schema_version: 1,
        id: MessageId::new(),
        operation_id: None,
        role: MessageRole::User,
        content: "hello".into(),
        context: vec![],
        incomplete: false,
        created_at: OffsetDateTime::now_utc(),
    };
    store
        .append_message(workspace, session_record.id, &message)
        .await
        .unwrap();
    let provider = ProviderRecord {
        schema_version: 1,
        provider: ProviderId::new("mock").unwrap(),
        sdk_version: "1.0.6".into(),
        model: None,
        continuation: ProviderSessionRef {
            provider: ProviderId::new("mock").unwrap(),
            opaque_id: "opaque-not-a-token".into(),
        },
        updated_at: OffsetDateTime::now_utc(),
    };
    store
        .save_provider(workspace, session_record.id, &provider)
        .unwrap();
    let loaded = store.load_session(workspace, session_record.id).unwrap();
    assert_eq!(loaded.title, "Session");
    assert_eq!(loaded.messages, vec![message]);
    assert_eq!(
        store.load_provider(workspace, session_record.id).unwrap(),
        provider
    );
    // Canonical history does not depend on provider continuation metadata.
    let missing_provider_session = session(workspace);
    store.create_session(&missing_provider_session).unwrap();
    assert_eq!(
        store
            .load_session(workspace, missing_provider_session.id)
            .unwrap()
            .title,
        "Session"
    );
    assert!(
        store
            .load_provider(workspace, missing_provider_session.id)
            .is_err()
    );
    let provider_bytes = fs::read_to_string(
        store
            .paths()
            .data
            .join("workspaces")
            .join(workspace.to_string())
            .join("sessions")
            .join(session_record.id.to_string())
            .join("provider.json"),
    )
    .unwrap();
    assert!(!provider_bytes.contains("credential"));
}

#[test]
fn corrupt_session_is_isolated_and_delete_needs_confirmation() {
    let root = tempdir().unwrap();
    let store = SessionStore::new(AppPaths::under(root.path())).unwrap();
    let workspace = WorkspaceId::new();
    let valid = session(workspace);
    store.create_session(&valid).unwrap();
    let corrupt_dir = store
        .paths()
        .data
        .join("workspaces")
        .join(workspace.to_string())
        .join("sessions")
        .join(SessionId::new().to_string());
    fs::create_dir_all(&corrupt_dir).unwrap();
    fs::write(corrupt_dir.join("session.json"), "broken").unwrap();
    let scan = store.list_sessions(workspace).unwrap();
    assert_eq!(scan.sessions.len(), 1);
    assert_eq!(scan.corrupt.len(), 1);
    assert!(matches!(
        store.delete_session(workspace, valid.id, false),
        Err(PersistenceError::ConfirmationRequired)
    ));
    store.delete_session(workspace, valid.id, true).unwrap();
}

#[test]
fn recents_are_bounded_and_ordered() {
    let mut state = AppState::default();
    for index in 0..20 {
        state.remember_workspace(RecentWorkspace {
            workspace_id: WorkspaceId::new(),
            path: format!("/tmp/{index}").into(),
            display_name: index.to_string(),
        });
    }
    assert_eq!(state.recent_workspaces.len(), RECENT_WORKSPACE_LIMIT);
    assert_eq!(state.recent_workspaces[0].display_name, "19");
}

#[tokio::test]
async fn artefacts_operations_and_explicit_history_clear_are_wisp_owned() {
    let root = tempdir().unwrap();
    let store = SessionStore::new(AppPaths::under(root.path())).unwrap();
    let workspace = WorkspaceId::new();
    let session = session(workspace);
    store.create_session(&session).unwrap();
    let operation = OperationRecord {
        schema_version: 1,
        id: OperationId::new(),
        session_id: session.id,
        provider: ProviderId::new("mock").unwrap(),
        model: ModelId::new("mock-deterministic").ok(),
        started_at: OffsetDateTime::now_utc(),
    };
    store
        .append_operation(workspace, session.id, &operation)
        .await
        .unwrap();
    let artefact = UiArtefact {
        schema_version: 1,
        id: ArtefactId::new(),
        operation_id: operation.id,
        revision: 0,
        kind: UiArtefactKind::Notification {
            level: NotificationLevel::Success,
            message: "done".into(),
        },
    };
    store
        .save_artefact(workspace, session.id, &artefact)
        .unwrap();
    assert_eq!(
        store.load_session(workspace, session.id).unwrap().artefacts,
        vec![artefact]
    );
    store.clear_session_history(workspace, session.id).unwrap();
    let cleared = store.load_session(workspace, session.id).unwrap();
    assert!(cleared.messages.is_empty());
    assert!(cleared.artefacts.is_empty());
}

#[tokio::test]
async fn durable_security_activity_and_log_retention_are_bounded() {
    let root = tempdir().unwrap();
    let store = SessionStore::new(AppPaths::under(root.path())).unwrap();
    let workspace = WorkspaceId::new();
    let session = session(workspace);
    store.create_session(&session).unwrap();
    let entry = ActivityEntry {
        schema_version: 1,
        id: ActivityId::new(),
        timestamp: OffsetDateTime::now_utc(),
        severity: ActivitySeverity::Information,
        category: ActivityCategory::Approval,
        session_id: Some(session.id),
        operation_id: Some(OperationId::new()),
        provider: ProviderId::new("mock").ok(),
        summary: "The exact write was approved.".into(),
        details: None,
        security_relevant: true,
    };
    store
        .append_activity(workspace, session.id, &entry)
        .await
        .unwrap();
    assert_eq!(
        store.load_activity(workspace, session.id).unwrap(),
        vec![entry]
    );

    let log_dir = store.paths().logs.clone();
    for index in 0..5 {
        fs::write(log_dir.join(format!("wisp-{index}.jsonl")), "{}\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    enforce_log_retention(&log_dir, 2).unwrap();
    assert_eq!(fs::read_dir(log_dir).unwrap().count(), 2);
}
