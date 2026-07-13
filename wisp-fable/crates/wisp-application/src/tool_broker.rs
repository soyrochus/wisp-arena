//! Tool Broker (tech spec §15, tasks 5.1–5.3).
//!
//! Registers exactly the R1 tool set, validates untrusted provider
//! arguments against typed structures, enforces at-most-once execution per
//! provider call ID, separates proposal from mutation (design D7), and
//! returns structured results — never raw panics (`WISP-TS-COP-027`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use tokio::sync::{oneshot, Mutex};

use wisp_domain::{
    ActivityCategory, ActivityEntry, ApprovalAction, ApprovalFingerprint, ApprovalId,
    ApprovalOutcome, ApprovalRequest, ArtefactId, ArtefactPayload, DiffPayload, OperationId,
    ProviderIdentity, ResourcePath, SessionId, ToolError, ToolRequest, ToolResult, UiArtefact,
};
use wisp_workspace::{ApprovedWrite, ReadLimit, WorkspaceGateway};

/// The R1 tool names (`WISP-TS-COP-026` set).
pub const TOOL_LIST: &str = "wisp_list_resources";
pub const TOOL_READ: &str = "wisp_read_resource";
pub const TOOL_SEARCH: &str = "wisp_search_resources";
pub const TOOL_PROPOSE_WRITE: &str = "wisp_propose_write";
pub const TOOL_APPLY_WRITE: &str = "wisp_apply_approved_write";

pub const ALL_TOOLS: &[&str] = &[
    TOOL_LIST,
    TOOL_READ,
    TOOL_SEARCH,
    TOOL_PROPOSE_WRITE,
    TOOL_APPLY_WRITE,
];

/// Channel used by tool executions to request an approval from the
/// coordinator-owned Approval Broker and await the user's decision.
pub type ApprovalRequester =
    tokio::sync::mpsc::Sender<(ApprovalRequest, oneshot::Sender<ApprovalOutcome>)>;

/// Context of the operation on whose behalf the tool runs.
#[derive(Debug, Clone)]
pub struct ToolContext {
    pub session_id: SessionId,
    pub operation_id: OperationId,
    pub provider: ProviderIdentity,
}

/// Everything a tool execution produced.
pub struct ToolExecution {
    pub result: ToolResult,
    /// Artefacts to show in the central history (e.g. a proposed diff).
    pub artefacts: Vec<UiArtefact>,
    /// Normalised activity entries for the journal.
    pub activity: Vec<ActivityEntry>,
}

#[derive(Clone)]
struct Proposal {
    target: ResourcePath,
    content: Vec<u8>,
}

/// Typed argument structures (`WISP-TS-COP-026`): unknown fields are
/// rejected, so a provider cannot smuggle extra directives.
mod args {
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct List {
        #[serde(default)]
        pub directory: Option<String>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Read {
        pub path: String,
        #[serde(default)]
        pub max_bytes: Option<u64>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Search {
        pub query: String,
        #[serde(default)]
        pub max_results: Option<usize>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ProposeWrite {
        pub path: String,
        pub content: String,
        #[serde(default)]
        pub title: Option<String>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ApplyWrite {
        pub path: String,
        pub content_sha256: String,
    }
}

pub struct ToolBroker {
    gateway: Arc<dyn WorkspaceGateway>,
    approval_tx: ApprovalRequester,
    /// Provider call IDs that already executed (`WISP-TS-TOOL-002`).
    executed_calls: Mutex<HashSet<String>>,
    /// Proposals produced by `wisp_propose_write`, keyed by content hash.
    proposals: Mutex<HashMap<String, Proposal>>,
}

impl ToolBroker {
    #[must_use]
    pub fn new(gateway: Arc<dyn WorkspaceGateway>, approval_tx: ApprovalRequester) -> Self {
        Self {
            gateway,
            approval_tx,
            executed_calls: Mutex::new(HashSet::new()),
            proposals: Mutex::new(HashMap::new()),
        }
    }

    /// Execute one validated tool request end to end.
    pub async fn execute(&self, context: &ToolContext, request: &ToolRequest) -> ToolExecution {
        // At-most-once per provider call ID.
        {
            let mut executed = self.executed_calls.lock().await;
            if !executed.insert(request.provider_call_id.clone()) {
                return failure(
                    context,
                    request,
                    ToolError::new(
                        "duplicate",
                        "This tool call was already executed and cannot run again",
                    ),
                );
            }
        }
        match request.tool_name.as_str() {
            TOOL_LIST => self.run_list(context, request).await,
            TOOL_READ => self.run_read(context, request).await,
            TOOL_SEARCH => self.run_search(context, request).await,
            TOOL_PROPOSE_WRITE => self.run_propose(context, request).await,
            TOOL_APPLY_WRITE => self.run_apply(context, request).await,
            other => failure(
                context,
                request,
                ToolError::new(
                    "unsupported",
                    format!("The tool '{other}' is not available in this version of WISP"),
                ),
            ),
        }
    }

    async fn run_list(&self, context: &ToolContext, request: &ToolRequest) -> ToolExecution {
        let parsed: args::List = match parse_args(&request.arguments) {
            Ok(parsed) => parsed,
            Err(error) => return failure(context, request, error),
        };
        let directory = match parsed.directory.as_deref() {
            None | Some("") | Some(".") => ResourcePath::root(),
            Some(input) => match ResourcePath::parse(input) {
                Ok(path) => path,
                Err(e) => {
                    return failure(context, request, ToolError::validation(e.to_string()))
                }
            },
        };
        match self.gateway.list(&directory).await {
            Ok(entries) => {
                let listing: Vec<serde_json::Value> = entries
                    .iter()
                    .map(|e| {
                        serde_json::json!({
                            "path": e.path.as_str(),
                            "kind": match e.kind {
                                wisp_domain::ResourceKind::Directory => "directory",
                                wisp_domain::ResourceKind::File => "file",
                            },
                            "sizeBytes": e.size_bytes,
                        })
                    })
                    .collect();
                success(
                    context,
                    request,
                    serde_json::json!({ "entries": listing }),
                    format!(
                        "Listed {} entries of '{}'",
                        listing.len(),
                        display_dir(&directory)
                    ),
                    false,
                )
            }
            Err(error) => failure(
                context,
                request,
                ToolError::new("execution", error.summary),
            ),
        }
    }

    async fn run_read(&self, context: &ToolContext, request: &ToolRequest) -> ToolExecution {
        let parsed: args::Read = match parse_args(&request.arguments) {
            Ok(parsed) => parsed,
            Err(error) => return failure(context, request, error),
        };
        let path = match ResourcePath::parse(&parsed.path) {
            Ok(path) => path,
            Err(e) => return failure(context, request, ToolError::validation(e.to_string())),
        };
        let limit = parsed
            .max_bytes
            .map_or_else(ReadLimit::default, |max_bytes| ReadLimit {
                max_bytes: max_bytes.min(ReadLimit::default().max_bytes),
            });
        match self.gateway.read(&path, limit).await {
            Ok(content) => success(
                context,
                request,
                serde_json::json!({
                    "path": content.path.as_str(),
                    "content": content.text,
                    "truncated": content.truncated,
                    "sizeBytes": content.size_bytes,
                }),
                format!("Read resource '{path}'"),
                false,
            ),
            Err(error) => failure(
                context,
                request,
                ToolError::new("execution", error.summary),
            ),
        }
    }

    async fn run_search(&self, context: &ToolContext, request: &ToolRequest) -> ToolExecution {
        let parsed: args::Search = match parse_args(&request.arguments) {
            Ok(parsed) => parsed,
            Err(error) => return failure(context, request, error),
        };
        if parsed.query.trim().is_empty() {
            return failure(
                context,
                request,
                ToolError::validation("The search query must not be empty"),
            );
        }
        let max_results = parsed.max_results.unwrap_or(50).min(500);
        match self.gateway.search(&parsed.query, max_results).await {
            Ok(entries) => {
                let hits: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
                success(
                    context,
                    request,
                    serde_json::json!({ "matches": hits }),
                    format!("Searched resources for '{}'", parsed.query),
                    false,
                )
            }
            Err(error) => failure(
                context,
                request,
                ToolError::new("execution", error.summary),
            ),
        }
    }

    /// `wisp_propose_write` never mutates (design D7): it records the
    /// proposal and produces a file-change artefact with a diff.
    async fn run_propose(&self, context: &ToolContext, request: &ToolRequest) -> ToolExecution {
        let parsed: args::ProposeWrite = match parse_args(&request.arguments) {
            Ok(parsed) => parsed,
            Err(error) => return failure(context, request, error),
        };
        let path = match ResourcePath::parse(&parsed.path) {
            Ok(path) => path,
            Err(e) => return failure(context, request, ToolError::validation(e.to_string())),
        };
        let content = parsed.content.into_bytes();
        let content_sha256 = hex::encode(Sha256::digest(&content));

        // Read the current content for the diff (missing file → creation).
        let before = self
            .gateway
            .read(&path, ReadLimit::default())
            .await
            .ok()
            .map(|c| c.text);
        let after = String::from_utf8_lossy(&content).into_owned();
        let unified_diff = build_unified_diff(before.as_deref(), &after, &path);

        {
            let mut proposals = self.proposals.lock().await;
            proposals.insert(
                content_sha256.clone(),
                Proposal {
                    target: path.clone(),
                    content,
                },
            );
        }

        let artefact = UiArtefact {
            id: ArtefactId::new(),
            operation_id: context.operation_id,
            title: parsed
                .title
                .or_else(|| Some(format!("Proposed change to '{path}'"))),
            payload: ArtefactPayload::FileDiff(DiffPayload {
                target: path.clone(),
                before,
                after,
                unified_diff,
                content_sha256: content_sha256.clone(),
            }),
        };

        let mut execution = success(
            context,
            request,
            serde_json::json!({
                "recorded": true,
                "path": path.as_str(),
                "contentSha256": content_sha256,
                "next": format!(
                    "Call {TOOL_APPLY_WRITE} with this path and contentSha256; the user will \
                     be asked for approval before anything is written."
                ),
            }),
            format!("Proposed a change to '{path}' (no file was modified)"),
            false,
        );
        execution.artefacts.push(artefact);
        execution
    }

    /// `wisp_apply_approved_write`: approval-gated atomic write of exactly
    /// the approved content hash.
    async fn run_apply(&self, context: &ToolContext, request: &ToolRequest) -> ToolExecution {
        let parsed: args::ApplyWrite = match parse_args(&request.arguments) {
            Ok(parsed) => parsed,
            Err(error) => return failure(context, request, error),
        };
        let path = match ResourcePath::parse(&parsed.path) {
            Ok(path) => path,
            Err(e) => return failure(context, request, ToolError::validation(e.to_string())),
        };
        let proposal = {
            let proposals = self.proposals.lock().await;
            proposals.get(&parsed.content_sha256).cloned()
        };
        let Some(proposal) = proposal else {
            return failure(
                context,
                request,
                ToolError::validation(
                    "No recorded proposal matches this content hash; call \
                     wisp_propose_write first",
                ),
            );
        };
        if proposal.target != path {
            // Target changed relative to the proposal: a materially
            // different action (`WISP-TS-AC-APP-002`).
            return failure(
                context,
                request,
                ToolError::validation(
                    "The target path does not match the recorded proposal",
                ),
            );
        }

        let action = ApprovalAction::WriteFile {
            content_sha256: parsed.content_sha256.clone(),
        };
        let fingerprint = ApprovalFingerprint::compute(
            context.operation_id,
            TOOL_APPLY_WRITE,
            Some(&path),
            &action,
        );
        let approval_request = ApprovalRequest {
            id: ApprovalId::new(),
            session_id: context.session_id,
            operation_id: context.operation_id,
            provider: context.provider.clone(),
            action,
            target: Some(path.clone()),
            summary: format!("Write the proposed content to '{path}'"),
            reason: None,
            fingerprint,
            created_at: time::OffsetDateTime::now_utc(),
        };
        let (outcome_tx, outcome_rx) = oneshot::channel();
        if self
            .approval_tx
            .send((approval_request, outcome_tx))
            .await
            .is_err()
        {
            return failure(
                context,
                request,
                ToolError::new("cancelled", "The application is shutting down"),
            );
        }
        let outcome = outcome_rx.await.unwrap_or(ApprovalOutcome::Invalidated);
        match outcome {
            ApprovalOutcome::Approved => {
                let write = self
                    .gateway
                    .write_atomic(ApprovedWrite {
                        path: path.clone(),
                        content: proposal.content.clone(),
                        content_sha256: parsed.content_sha256.clone(),
                    })
                    .await;
                match write {
                    Ok(result) => {
                        let mut execution = success(
                            context,
                            request,
                            serde_json::json!({
                                "written": true,
                                "path": result.path.as_str(),
                                "bytesWritten": result.bytes_written,
                                "created": result.created,
                            }),
                            format!("Approved write applied to '{path}'"),
                            true,
                        );
                        // A consumed proposal cannot be applied twice.
                        let mut proposals = self.proposals.lock().await;
                        proposals.remove(&parsed.content_sha256);
                        drop(proposals);
                        execution.activity.push(
                            write_audit_entry(context, &path, "applied"),
                        );
                        execution
                    }
                    Err(error) => {
                        let mut execution = failure(
                            context,
                            request,
                            ToolError::new("execution", error.summary.clone()),
                        );
                        execution
                            .activity
                            .push(write_audit_entry(context, &path, "failed"));
                        execution
                    }
                }
            }
            ApprovalOutcome::Rejected => {
                // Structured denial, presented as a normal outcome
                // (`WISP-FR-ERR-011`, AC-007).
                let mut execution = failure(
                    context,
                    request,
                    ToolError::denied("The user rejected this write"),
                );
                execution
                    .activity
                    .push(write_audit_entry(context, &path, "rejected"));
                execution
            }
            ApprovalOutcome::Invalidated => failure(
                context,
                request,
                ToolError::new(
                    "cancelled",
                    "The approval request was invalidated before a decision",
                ),
            ),
        }
    }
}

fn parse_args<T: serde::de::DeserializeOwned>(value: &serde_json::Value) -> Result<T, ToolError> {
    serde_json::from_value(value.clone())
        .map_err(|e| ToolError::validation(format!("Invalid tool arguments: {e}")))
}

fn display_dir(directory: &ResourcePath) -> String {
    if directory.is_root() {
        "the workspace root".to_owned()
    } else {
        directory.to_string()
    }
}

fn build_unified_diff(before: Option<&str>, after: &str, path: &ResourcePath) -> String {
    let old = before.unwrap_or("");
    let diff = similar::TextDiff::from_lines(old, after);
    diff.unified_diff()
        .context_radius(3)
        .header(
            &format!("a/{path}"),
            &format!("b/{path}"),
        )
        .to_string()
}

fn base_activity(context: &ToolContext, summary: String, security_relevant: bool) -> ActivityEntry {
    let entry = ActivityEntry::info(ActivityCategory::Tool, summary)
        .with_session(context.session_id)
        .with_operation(context.operation_id)
        .with_provider(context.provider.id.clone());
    if security_relevant {
        entry.security_relevant()
    } else {
        entry
    }
}

fn write_audit_entry(context: &ToolContext, path: &ResourcePath, outcome: &str) -> ActivityEntry {
    ActivityEntry::info(
        ActivityCategory::Approval,
        format!("Write to '{path}': {outcome}"),
    )
    .with_session(context.session_id)
    .with_operation(context.operation_id)
    .with_provider(context.provider.id.clone())
    .security_relevant()
}

fn success(
    context: &ToolContext,
    request: &ToolRequest,
    payload: serde_json::Value,
    summary: String,
    security_relevant: bool,
) -> ToolExecution {
    ToolExecution {
        result: ToolResult::Success { payload },
        artefacts: Vec::new(),
        activity: vec![base_activity(context, summary, security_relevant)],
    }
}

fn failure(context: &ToolContext, request: &ToolRequest, error: ToolError) -> ToolExecution {
    let summary = format!(
        "Tool '{}' did not run: {} ({})",
        request.tool_name, error.message, error.code
    );
    ToolExecution {
        result: ToolResult::Failure { error },
        artefacts: Vec::new(),
        activity: vec![base_activity(context, summary, false)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wisp_domain::{ProviderId, ToolCallId};
    use wisp_workspace::LocalWorkspaceGateway;

    fn context() -> ToolContext {
        ToolContext {
            session_id: SessionId::new(),
            operation_id: OperationId::new(),
            provider: ProviderIdentity {
                id: ProviderId("mock".into()),
                display_name: "Mock".into(),
                implementation_version: None,
            },
        }
    }

    fn tool_request(name: &str, arguments: serde_json::Value) -> ToolRequest {
        let call_id = ToolCallId::new();
        ToolRequest {
            call_id,
            provider_call_id: format!("prov-{call_id}"),
            operation_id: OperationId::new(),
            tool_name: name.into(),
            arguments,
        }
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        broker: ToolBroker,
        approvals:
            tokio::sync::mpsc::Receiver<(ApprovalRequest, oneshot::Sender<ApprovalOutcome>)>,
        root: std::path::PathBuf,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("notes.txt"), "existing text").unwrap();
        let gateway = Arc::new(LocalWorkspaceGateway::new(dir.path()).unwrap());
        let (tx, rx) = tokio::sync::mpsc::channel(8);
        let root = dir.path().to_path_buf();
        Fixture {
            _dir: dir,
            broker: ToolBroker::new(gateway, tx),
            approvals: rx,
            root,
        }
    }

    #[tokio::test]
    async fn invalid_arguments_are_rejected_structurally() {
        let f = fixture();
        let request = tool_request(TOOL_READ, serde_json::json!({"paht": "x"}));
        let execution = f.broker.execute(&context(), &request).await;
        assert!(matches!(
            execution.result,
            ToolResult::Failure { error } if error.code == "validation"
        ));
    }

    #[tokio::test]
    async fn duplicate_provider_call_id_does_not_execute_twice() {
        let f = fixture();
        let request = tool_request(TOOL_LIST, serde_json::json!({}));
        let first = f.broker.execute(&context(), &request).await;
        assert!(matches!(first.result, ToolResult::Success { .. }));
        let second = f.broker.execute(&context(), &request).await;
        assert!(matches!(
            second.result,
            ToolResult::Failure { error } if error.code == "duplicate"
        ));
    }

    #[tokio::test]
    async fn propose_write_creates_artefact_without_mutation() {
        let f = fixture();
        let request = tool_request(
            TOOL_PROPOSE_WRITE,
            serde_json::json!({"path": "new/report.md", "content": "# Report\nBody\n"}),
        );
        let execution = f.broker.execute(&context(), &request).await;
        assert!(matches!(execution.result, ToolResult::Success { .. }));
        assert_eq!(execution.artefacts.len(), 1);
        assert!(
            !f.root.join("new/report.md").exists(),
            "propose must not mutate"
        );
    }

    #[tokio::test]
    async fn apply_write_waits_for_approval_and_writes_on_allow() {
        let mut f = fixture();
        let ctx = context();
        let content = "approved content";
        let propose = tool_request(
            TOOL_PROPOSE_WRITE,
            serde_json::json!({"path": "out.txt", "content": content}),
        );
        let proposed = f.broker.execute(&ctx, &propose).await;
        let hash = match &proposed.result {
            ToolResult::Success { payload } => {
                payload["contentSha256"].as_str().unwrap().to_owned()
            }
            other => panic!("unexpected: {other:?}"),
        };

        let apply = tool_request(
            TOOL_APPLY_WRITE,
            serde_json::json!({"path": "out.txt", "content_sha256": hash}),
        );
        let broker = &f.broker;
        let (execution, approval) = tokio::join!(broker.execute(&ctx, &apply), async {
            let (request, respond) = f.approvals.recv().await.unwrap();
            assert!(!f.root.join("out.txt").exists(), "no mutation before approval");
            respond.send(ApprovalOutcome::Approved).unwrap();
            request
        });
        assert!(matches!(execution.result, ToolResult::Success { .. }));
        assert_eq!(approval.target.unwrap().as_str(), "out.txt");
        assert_eq!(
            std::fs::read_to_string(f.root.join("out.txt")).unwrap(),
            content
        );
        assert!(execution.activity.iter().any(|a| a.security_relevant));
    }

    #[tokio::test]
    async fn apply_write_rejection_leaves_file_untouched() {
        let mut f = fixture();
        let ctx = context();
        let propose = tool_request(
            TOOL_PROPOSE_WRITE,
            serde_json::json!({"path": "notes.txt", "content": "overwritten!"}),
        );
        let proposed = f.broker.execute(&ctx, &propose).await;
        let hash = match &proposed.result {
            ToolResult::Success { payload } => {
                payload["contentSha256"].as_str().unwrap().to_owned()
            }
            other => panic!("unexpected: {other:?}"),
        };
        let apply = tool_request(
            TOOL_APPLY_WRITE,
            serde_json::json!({"path": "notes.txt", "content_sha256": hash}),
        );
        let broker = &f.broker;
        let (execution, ()) = tokio::join!(broker.execute(&ctx, &apply), async {
            let (_, respond) = f.approvals.recv().await.unwrap();
            respond.send(ApprovalOutcome::Rejected).unwrap();
        });
        assert!(matches!(
            &execution.result,
            ToolResult::Failure { error } if error.code == "denied"
        ));
        assert_eq!(
            std::fs::read_to_string(f.root.join("notes.txt")).unwrap(),
            "existing text"
        );
    }

    #[tokio::test]
    async fn apply_without_matching_proposal_fails() {
        let f = fixture();
        let apply = tool_request(
            TOOL_APPLY_WRITE,
            serde_json::json!({"path": "x.txt", "content_sha256": "deadbeef"}),
        );
        let execution = f.broker.execute(&context(), &apply).await;
        assert!(matches!(
            execution.result,
            ToolResult::Failure { error } if error.code == "validation"
        ));
    }

    #[tokio::test]
    async fn apply_with_changed_target_fails() {
        let mut f = fixture();
        let ctx = context();
        let propose = tool_request(
            TOOL_PROPOSE_WRITE,
            serde_json::json!({"path": "a.txt", "content": "abc"}),
        );
        let proposed = f.broker.execute(&ctx, &propose).await;
        let hash = match &proposed.result {
            ToolResult::Success { payload } => {
                payload["contentSha256"].as_str().unwrap().to_owned()
            }
            other => panic!("unexpected: {other:?}"),
        };
        // WISP-TS-AC-APP-002: same hash, different target — refused before
        // any approval is even requested.
        let apply = tool_request(
            TOOL_APPLY_WRITE,
            serde_json::json!({"path": "b.txt", "content_sha256": hash}),
        );
        let execution = f.broker.execute(&ctx, &apply).await;
        assert!(matches!(
            execution.result,
            ToolResult::Failure { error } if error.code == "validation"
        ));
        assert!(f.approvals.try_recv().is_err(), "no approval requested");
    }

    #[tokio::test]
    async fn traversal_paths_rejected_via_tools() {
        let f = fixture();
        // WISP-TS-AC-WS-001 at the tool layer.
        for (tool, args) in [
            (TOOL_READ, serde_json::json!({"path": "../secret"})),
            (TOOL_READ, serde_json::json!({"path": "/etc/passwd"})),
            (
                TOOL_PROPOSE_WRITE,
                serde_json::json!({"path": "../evil.txt", "content": "x"}),
            ),
        ] {
            let execution = f.broker.execute(&context(), &tool_request(tool, args)).await;
            assert!(
                matches!(
                    &execution.result,
                    ToolResult::Failure { error } if error.code == "validation"
                ),
                "{tool} must reject the path"
            );
        }
    }

    #[tokio::test]
    async fn delete_class_tools_do_not_exist() {
        let f = fixture();
        let execution = f
            .broker
            .execute(
                &context(),
                &tool_request("wisp_delete_resource", serde_json::json!({"path": "x"})),
            )
            .await;
        assert!(matches!(
            execution.result,
            ToolResult::Failure { error } if error.code == "unsupported"
        ));
    }
}
