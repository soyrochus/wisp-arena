use std::fs;
use tempfile::tempdir;
use wisp_domain::{ResourcePath, WriteProposal};
use wisp_workspace::*;

#[tokio::test]
async fn open_does_not_modify_workspace_and_lists_directories_first() {
    let root = tempdir().unwrap();
    fs::write(root.path().join("z.txt"), "hello").unwrap();
    fs::create_dir(root.path().join("a-dir")).unwrap();
    let before: Vec<_> = fs::read_dir(root.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    let gateway =
        LocalWorkspaceGateway::new(Workspace::open(root.path()).unwrap(), [".git".into()]);
    let entries = gateway
        .list(None, None, CancellationToken::new())
        .await
        .unwrap();
    assert!(entries[0].is_directory);
    let after: Vec<_> = fs::read_dir(root.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(before.len(), after.len());
}

#[tokio::test]
async fn bounded_preview_has_safe_fallbacks() {
    let root = tempdir().unwrap();
    fs::write(root.path().join("large.txt"), "0123456789").unwrap();
    fs::write(root.path().join("binary.bin"), [0, 1, 2]).unwrap();
    let gateway = LocalWorkspaceGateway::new(Workspace::open(root.path()).unwrap(), []);
    assert!(matches!(
        gateway
            .preview(
                ResourcePath::parse("large.txt").unwrap(),
                3,
                CancellationToken::new()
            )
            .await
            .unwrap(),
        Preview::MetadataOnly { .. }
    ));
    assert!(matches!(
        gateway
            .preview(
                ResourcePath::parse("binary.bin").unwrap(),
                10,
                CancellationToken::new()
            )
            .await
            .unwrap(),
        Preview::MetadataOnly { .. }
    ));
}

#[tokio::test]
async fn atomic_write_rejects_stale_content_and_applies_exact_new_file() {
    let root = tempdir().unwrap();
    fs::create_dir(root.path().join("reports")).unwrap();
    let gateway = LocalWorkspaceGateway::new(Workspace::open(root.path()).unwrap(), []);
    let content = "approved content";
    let proposal = WriteProposal {
        target: ResourcePath::parse("reports/summary.md").unwrap(),
        content: content.into(),
        content_digest: hex_digest(content.as_bytes()),
        base_digest: None,
        policy_version: 1,
    };
    gateway
        .apply_write(proposal.clone(), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(root.path().join("reports/summary.md")).unwrap(),
        content
    );
    assert!(matches!(
        gateway
            .apply_write(proposal, CancellationToken::new())
            .await,
        Err(WorkspaceError::StaleTarget)
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn canonical_containment_rejects_symlink_escape() {
    use std::os::unix::fs::symlink;
    let root = tempdir().unwrap();
    let outside = tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), "secret").unwrap();
    symlink(outside.path(), root.path().join("escape")).unwrap();
    let gateway = LocalWorkspaceGateway::new(Workspace::open(root.path()).unwrap(), []);
    assert!(matches!(
        gateway
            .read_text(
                ResourcePath::parse("escape/secret.txt").unwrap(),
                100,
                CancellationToken::new()
            )
            .await,
        Err(WorkspaceError::OutsideWorkspace)
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn approved_target_is_revalidated_after_parent_becomes_symlink() {
    use std::os::unix::fs::symlink;
    let root = tempdir().unwrap();
    let outside = tempdir().unwrap();
    fs::create_dir(root.path().join("safe")).unwrap();
    let content = "approved only here";
    let proposal = WriteProposal {
        target: ResourcePath::parse("safe/report.md").unwrap(),
        content: content.into(),
        content_digest: hex_digest(content.as_bytes()),
        base_digest: None,
        policy_version: 1,
    };
    fs::remove_dir(root.path().join("safe")).unwrap();
    symlink(outside.path(), root.path().join("safe")).unwrap();
    let gateway = LocalWorkspaceGateway::new(Workspace::open(root.path()).unwrap(), []);
    assert!(matches!(
        gateway
            .apply_write(proposal, CancellationToken::new())
            .await,
        Err(WorkspaceError::OutsideWorkspace)
    ));
    assert!(!outside.path().join("report.md").exists());
}

#[test]
fn context_snapshot_retains_missing_selection() {
    let root = tempdir().unwrap();
    let workspace = Workspace::open(root.path()).unwrap();
    let missing = ResourcePath::parse("missing.md").unwrap();
    let mut selection = ContextSelection::default();
    selection.add_file(missing.clone());
    let snapshot = selection.snapshot(&workspace);
    assert_eq!(snapshot[0].path, missing);
    assert!(!snapshot[0].available);
}

#[tokio::test]
async fn recursive_search_is_bounded_case_insensitive_and_skips_hidden_names() {
    let root = tempdir().unwrap();
    fs::create_dir_all(root.path().join("Reports/2026")).unwrap();
    fs::create_dir(root.path().join("target")).unwrap();
    fs::write(root.path().join("Reports/2026/Summary.MD"), "ok").unwrap();
    fs::write(root.path().join("target/summary.md"), "hidden").unwrap();
    let gateway =
        LocalWorkspaceGateway::new(Workspace::open(root.path()).unwrap(), ["target".into()]);
    let results = gateway
        .search("summary".into(), 1, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].as_str(), "Reports/2026/Summary.MD");
}

#[tokio::test]
async fn large_tree_search_and_cancel_remain_bounded() {
    let root = tempdir().unwrap();
    for directory in 0..20 {
        let path = root.path().join(format!("section-{directory}"));
        fs::create_dir(&path).unwrap();
        for file in 0..20 {
            fs::write(path.join(format!("result-{file}.md")), "bounded").unwrap();
        }
    }
    let gateway = LocalWorkspaceGateway::new(Workspace::open(root.path()).unwrap(), []);
    let results = gateway
        .search("result".into(), 17, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(results.len(), 17);

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert!(matches!(
        gateway.search("result".into(), 17, cancelled).await,
        Err(WorkspaceError::Cancelled)
    ));
}

#[tokio::test]
async fn atomic_replacement_uses_base_identity_and_exact_bytes() {
    let root = tempdir().unwrap();
    fs::write(root.path().join("report.md"), "before").unwrap();
    let gateway = LocalWorkspaceGateway::new(Workspace::open(root.path()).unwrap(), []);
    let after = "after\nwith exact bytes";
    let proposal = WriteProposal {
        target: ResourcePath::parse("report.md").unwrap(),
        content: after.into(),
        content_digest: hex_digest(after.as_bytes()),
        base_digest: Some(hex_digest(b"before")),
        policy_version: 1,
    };
    gateway
        .apply_write(proposal, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        fs::read(root.path().join("report.md")).unwrap(),
        after.as_bytes()
    );
}

#[cfg(unix)]
#[tokio::test]
async fn atomic_write_failure_leaves_existing_target_unchanged() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempdir().unwrap();
    fs::write(root.path().join("report.md"), "before").unwrap();
    let gateway = LocalWorkspaceGateway::new(Workspace::open(root.path()).unwrap(), []);
    let proposal = WriteProposal {
        target: ResourcePath::parse("report.md").unwrap(),
        content: "after".into(),
        content_digest: hex_digest(b"after"),
        base_digest: Some(hex_digest(b"before")),
        policy_version: 1,
    };
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let result = gateway
        .apply_write(proposal, CancellationToken::new())
        .await;
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(result, Err(WorkspaceError::Io(_))));
    assert_eq!(
        fs::read_to_string(root.path().join("report.md")).unwrap(),
        "before"
    );
}
