use crate::ApprovalBroker;
use async_trait::async_trait;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};
use wisp_domain::{
    ApprovalId, ResourcePath, ToolKind, ToolRequest, ToolResult, WispError, WispErrorKind,
    WriteProposal,
};

#[async_trait]
pub trait ToolExecutor: Send + Sync {
    async fn list(&self, path: Option<ResourcePath>) -> Result<serde_json::Value, WispError>;
    async fn read_text(&self, path: ResourcePath) -> Result<String, WispError>;
    async fn search(&self, query: String) -> Result<Vec<ResourcePath>, WispError>;
    async fn apply_write(&self, proposal: WriteProposal) -> Result<(), WispError>;
}

pub struct ToolBroker {
    executor: Arc<dyn ToolExecutor>,
    approvals: Arc<ApprovalBroker>,
    results: Mutex<HashMap<wisp_domain::ToolCallId, ToolResult>>,
    cancelled_operations: Mutex<HashSet<wisp_domain::OperationId>>,
}
impl ToolBroker {
    pub fn new(executor: Arc<dyn ToolExecutor>, approvals: Arc<ApprovalBroker>) -> Self {
        Self {
            executor,
            approvals,
            results: Mutex::new(HashMap::new()),
            cancelled_operations: Mutex::new(HashSet::new()),
        }
    }
    pub fn invalidate_operation(&self, operation: wisp_domain::OperationId) {
        self.cancelled_operations
            .lock()
            .expect("cancelled operation set poisoned")
            .insert(operation);
    }
    pub async fn execute(&self, request: ToolRequest) -> ToolResult {
        if let Some(result) = self
            .results
            .lock()
            .expect("tool results poisoned")
            .get(&request.id)
            .cloned()
        {
            return result;
        }
        if self
            .cancelled_operations
            .lock()
            .expect("cancelled operation set poisoned")
            .contains(&request.operation_id)
        {
            return ToolResult {
                success: false,
                value: serde_json::json!({"cancelled": true}),
                safe_message: "The tool call was cancelled with its WISP request.".into(),
            };
        }
        let result = self
            .execute_once(&request)
            .await
            .unwrap_or_else(|error| ToolResult {
                success: false,
                value: serde_json::json!({"error_kind": error.kind.to_string()}),
                safe_message: error.summary,
            });
        self.results
            .lock()
            .expect("tool results poisoned")
            .insert(request.id, result.clone());
        result
    }
    async fn execute_once(&self, request: &ToolRequest) -> Result<ToolResult, WispError> {
        let value = match request.kind {
            ToolKind::ListResources => {
                let args: PathArgs = decode(&request.arguments)?;
                self.executor.list(args.path).await?
            }
            ToolKind::ReadResource => {
                let args: RequiredPath = decode(&request.arguments)?;
                serde_json::json!({"content": self.executor.read_text(args.path).await?})
            }
            ToolKind::SearchResources => {
                let args: SearchArgs = decode(&request.arguments)?;
                serde_json::to_value(self.executor.search(args.query).await?)
                    .map_err(|_| validation_error())?
            }
            ToolKind::ProposeWrite => {
                let args: ProposeArgs = decode(&request.arguments)?;
                if args.content.len() > 1_048_576 {
                    return Err(validation_error());
                }
                let digest = format!("{:x}", Sha256::digest(args.content.as_bytes()));
                let proposal = WriteProposal {
                    target: args.path,
                    content: args.content,
                    content_digest: digest,
                    base_digest: args.base_digest,
                    policy_version: 1,
                };
                serde_json::to_value(proposal).map_err(|_| validation_error())?
            }
            ToolKind::ApplyApprovedWrite => {
                let args: ApplyArgs = decode(&request.arguments)?;
                let argument_digest = args.proposal.approval_argument_digest();
                let expected_fingerprint = wisp_domain::ApprovalRequest::fingerprint(
                    request.operation_id,
                    request.id,
                    &args.proposal.target,
                    &argument_digest,
                    args.proposal.policy_version,
                );
                if !args.proposal.content_matches_digest()
                    || args.fingerprint != expected_fingerprint
                {
                    return Err(WispError::safe(
                        WispErrorKind::ToolDenied,
                        "The proposed file change no longer matches the approved action.",
                        "approval-fingerprint-mismatch",
                    ));
                }
                if !self
                    .approvals
                    .is_authorized(args.approval_id, &args.fingerprint)
                {
                    return Err(WispError::safe(
                        WispErrorKind::ToolDenied,
                        "The exact file change has not been approved.",
                        "approval-required",
                    ));
                }
                self.executor.apply_write(args.proposal).await?;
                serde_json::json!({"applied": true})
            }
        };
        Ok(ToolResult {
            success: true,
            value,
            safe_message: "Tool completed".into(),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathArgs {
    path: Option<ResourcePath>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequiredPath {
    path: ResourcePath,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchArgs {
    query: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposeArgs {
    path: ResourcePath,
    content: String,
    base_digest: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplyArgs {
    approval_id: ApprovalId,
    fingerprint: String,
    proposal: WriteProposal,
}
fn decode<T: for<'de> Deserialize<'de>>(value: &serde_json::Value) -> Result<T, WispError> {
    serde_json::from_value(value.clone()).map_err(|_| validation_error())
}
fn validation_error() -> WispError {
    WispError::safe(
        WispErrorKind::ToolValidation,
        "The provider supplied invalid tool arguments.",
        "tool-schema-invalid",
    )
}
