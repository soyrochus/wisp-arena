//! Confined GitHub Copilot provider adapter.

use async_trait::async_trait;
use github_copilot_sdk::handler::{
    ElicitationHandler, PermissionHandler, PermissionResult, UserInputHandler, UserInputResponse,
};
use github_copilot_sdk::session_events::ReasoningSummary;
use github_copilot_sdk::session_fs::{
    DirEntry, DirEntryKind, FileInfo, FsError, FsErrorKind, SessionFsConfig, SessionFsConventions,
    SessionFsProvider,
};
use github_copilot_sdk::tool::ToolHandler;
use github_copilot_sdk::{
    CliProgram, Client, ClientMode, ClientOptions, ResumeSessionConfig, SessionConfig,
    SystemMessageConfig, Transport,
};
use github_copilot_sdk::{
    ElicitationRequest, ElicitationResult, PermissionRequestData, Tool, ToolInvocation,
};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use time::OffsetDateTime;
use tokio::sync::RwLock;
use tokio::time::timeout;
use wisp_domain::*;

pub const SDK_VERSION: &str = "1.0.6";
/// Exact CLI snapshot embedded by `github-copilot-sdk` 1.0.6.
pub const BUNDLED_CLI_VERSION: &str = "1.0.69";
pub const STARTUP_TIMEOUT: Duration = Duration::from_secs(15);
pub const HEALTH_TIMEOUT: Duration = Duration::from_secs(5);
pub const MODEL_TIMEOUT: Duration = Duration::from_secs(10);
pub const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

pub const WISP_SYSTEM_INSTRUCTIONS: &str = r#"You are assisting a knowledge worker through WISP. WISP owns all local access and actions. Use only WISP-declared tools with workspace-relative paths. Never imply that you can bypass host validation or approval. File changes require an immutable proposal and explicit host approval. Structured questions must use supported WISP input. Return readable, non-executable content; do not request Canvas, scripts, plug-ins, shell access, memory, infinite sessions, or hidden-reasoning display. Explain limitations in ordinary language."#;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostFsEntry {
    pub name: String,
    pub is_directory: bool,
    pub size: Option<u64>,
}

#[async_trait]
pub trait CopilotHost: Send + Sync + 'static {
    async fn read_workspace_text(
        &self,
        session: SessionId,
        operation: OperationId,
        path: ResourcePath,
    ) -> Result<String, WispError>;
    async fn list_workspace(
        &self,
        path: Option<ResourcePath>,
    ) -> Result<Vec<HostFsEntry>, WispError>;
    async fn workspace_exists(&self, path: ResourcePath) -> Result<bool, WispError>;
    async fn apply_workspace_write(
        &self,
        session: SessionId,
        operation: OperationId,
        path: ResourcePath,
        content: String,
    ) -> Result<(), WispError>;
    async fn execute_tool(
        &self,
        session: SessionId,
        operation: OperationId,
        call: ToolCallId,
        kind: ToolKind,
        arguments: serde_json::Value,
    ) -> wisp_domain::ToolResult;
    async fn request_permission(
        &self,
        session: SessionId,
        operation: OperationId,
        call: ToolCallId,
        data: serde_json::Value,
    ) -> ApprovalDecision;
    async fn request_form(
        &self,
        session: SessionId,
        operation: OperationId,
        message: String,
        schema: serde_json::Value,
    ) -> Option<serde_json::Value>;
    async fn request_question(
        &self,
        session: SessionId,
        operation: OperationId,
        question: String,
        choices: Vec<String>,
        allow_freeform: bool,
    ) -> Option<String>;
}

struct ClosedHost;
#[async_trait]
impl CopilotHost for ClosedHost {
    async fn read_workspace_text(
        &self,
        _: SessionId,
        _: OperationId,
        _: ResourcePath,
    ) -> Result<String, WispError> {
        Err(provider_error("copilot-host-not-configured"))
    }
    async fn list_workspace(&self, _: Option<ResourcePath>) -> Result<Vec<HostFsEntry>, WispError> {
        Err(provider_error("copilot-host-not-configured"))
    }
    async fn workspace_exists(&self, _: ResourcePath) -> Result<bool, WispError> {
        Ok(false)
    }
    async fn apply_workspace_write(
        &self,
        _: SessionId,
        _: OperationId,
        _: ResourcePath,
        _: String,
    ) -> Result<(), WispError> {
        Err(provider_error("copilot-host-not-configured"))
    }
    async fn execute_tool(
        &self,
        _: SessionId,
        _: OperationId,
        _: ToolCallId,
        _: ToolKind,
        _: serde_json::Value,
    ) -> wisp_domain::ToolResult {
        wisp_domain::ToolResult {
            success: false,
            value: serde_json::json!({"error":"host unavailable"}),
            safe_message: "The WISP host is unavailable.".into(),
        }
    }
    async fn request_permission(
        &self,
        _: SessionId,
        _: OperationId,
        _: ToolCallId,
        _: serde_json::Value,
    ) -> ApprovalDecision {
        ApprovalDecision::Reject
    }
    async fn request_form(
        &self,
        _: SessionId,
        _: OperationId,
        _: String,
        _: serde_json::Value,
    ) -> Option<serde_json::Value> {
        None
    }
    async fn request_question(
        &self,
        _: SessionId,
        _: OperationId,
        _: String,
        _: Vec<String>,
        _: bool,
    ) -> Option<String> {
        None
    }
}

#[derive(Clone, Debug)]
pub struct CopilotConfig {
    pub runtime_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub cli_override: Option<PathBuf>,
    pub allow_development_environment_token: bool,
}

impl CopilotConfig {
    pub fn client_options(&self) -> ClientOptions {
        let (environment, remove) =
            minimized_child_environment(self.allow_development_environment_token);
        let mut options = ClientOptions::new()
            .with_mode(ClientMode::Empty)
            .with_transport(Transport::Stdio)
            .with_cwd(&self.runtime_dir)
            .with_base_directory(&self.runtime_dir)
            .with_bundled_cli_extract_dir(&self.cache_dir)
            .with_enable_remote_sessions(false)
            .with_session_fs(SessionFsConfig::new(
                "/workspace",
                "/state",
                SessionFsConventions::Posix,
            ))
            .with_use_logged_in_user(true)
            .with_env(environment)
            .with_env_remove(remove);
        if let Some(program) = &self.cli_override {
            options = options.with_program(CliProgram::Path(program.clone()));
        }
        options
    }
}

pub fn minimized_child_environment(
    allow_development_token: bool,
) -> (Vec<(OsString, OsString)>, Vec<OsString>) {
    let mut allowed: HashSet<&'static str> = [
        "PATH",
        "HOME",
        "USER",
        "TMP",
        "TEMP",
        "TMPDIR",
        "SystemRoot",
        "WINDIR",
        "COMSPEC",
        "PATHEXT",
        "LANG",
        "LC_ALL",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
    ]
    .into_iter()
    .collect();
    if allow_development_token {
        allowed.extend(["GH_TOKEN", "GITHUB_TOKEN", "GH_HOST"]);
    }
    let mut set = Vec::new();
    let mut remove = Vec::new();
    for (key, value) in std::env::vars_os() {
        if key.to_str().is_some_and(|name| allowed.contains(name)) {
            set.push((key, value));
        } else {
            remove.push(key);
        }
    }
    (set, remove)
}

pub struct CopilotProvider {
    config: CopilotConfig,
    host: Arc<dyn CopilotHost>,
    client: RwLock<Option<Client>>,
    status: RwLock<ProviderStatus>,
    account: RwLock<Option<String>>,
}
impl CopilotProvider {
    pub fn new(config: CopilotConfig) -> Self {
        Self::with_host(config, Arc::new(ClosedHost))
    }
    pub fn with_host(config: CopilotConfig, host: Arc<dyn CopilotHost>) -> Self {
        Self {
            config,
            host,
            client: RwLock::new(None),
            status: RwLock::new(ProviderStatus::Unavailable),
            account: RwLock::new(None),
        }
    }
    pub async fn authenticated_account(&self) -> Option<String> {
        self.account.read().await.clone()
    }
    async fn client(&self) -> Result<Client, WispError> {
        self.client.read().await.clone().ok_or_else(|| {
            WispError::safe(
                WispErrorKind::ProviderUnavailable,
                "GitHub Copilot is not ready.",
                "copilot-not-started",
            )
        })
    }
}

#[async_trait]
impl AgentProvider for CopilotProvider {
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity {
            id: ProviderId::new("github-copilot").expect("static provider ID"),
            display_name: "GitHub Copilot".into(),
            implementation_version: Some(format!(
                "SDK {SDK_VERSION}; bundled CLI {BUNDLED_CLI_VERSION}"
            )),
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
        if self.client.read().await.is_some() {
            return Ok(());
        }
        *self.status.write().await = ProviderStatus::Connecting;
        tokio::fs::create_dir_all(&self.config.runtime_dir)
            .await
            .map_err(|_| provider_error("copilot-runtime-directory"))?;
        tokio::fs::create_dir_all(&self.config.cache_dir)
            .await
            .map_err(|_| provider_error("copilot-cache-directory"))?;
        let client = timeout(STARTUP_TIMEOUT, Client::start(self.config.client_options()))
            .await
            .map_err(|_| provider_error("copilot-start-timeout"))?
            .map_err(|_| provider_error("copilot-start-failed"))?;
        timeout(HEALTH_TIMEOUT, client.ping(Some("wisp-health")))
            .await
            .map_err(|_| provider_error("copilot-health-timeout"))?
            .map_err(|_| provider_error("copilot-health-failed"))?;
        match client.get_auth_status().await {
            Ok(auth) if auth.is_authenticated => {
                *self.account.write().await = auth.login;
                *self.status.write().await = ProviderStatus::Ready;
            }
            Ok(_) => {
                *self.status.write().await = ProviderStatus::AuthenticationRequired;
                let _ = timeout(SHUTDOWN_TIMEOUT, client.stop()).await;
                return Err(WispError::safe(
                    WispErrorKind::AuthenticationRequired,
                    "Sign in to GitHub Copilot, then try again.",
                    "copilot-authentication-required",
                ));
            }
            Err(_) => {
                *self.status.write().await = ProviderStatus::Error;
                let _ = timeout(SHUTDOWN_TIMEOUT, client.stop()).await;
                return Err(provider_error("copilot-auth-status-failed"));
            }
        }
        *self.client.write().await = Some(client);
        Ok(())
    }
    async fn status(&self) -> ProviderStatus {
        self.status.read().await.clone()
    }
    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, WispError> {
        let client = self.client().await?;
        let models = timeout(MODEL_TIMEOUT, client.list_models())
            .await
            .map_err(|_| provider_error("copilot-model-timeout"))?
            .map_err(|_| provider_error("copilot-model-list-failed"))?;
        Ok(models
            .into_iter()
            .filter_map(|model| {
                ModelId::new(model.id).ok().map(|id| ModelDescriptor {
                    id,
                    display_name: model.name,
                    is_default: false,
                })
            })
            .collect())
    }
    async fn create_session(
        &self,
        request: CreateProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError> {
        let client = self.client().await?;
        let bridge = Arc::new(SessionHostBridge::new(
            self.host.clone(),
            request.session_id,
            self.config
                .runtime_dir
                .join("sessions")
                .join(request.session_id.to_string()),
        ));
        let config = configure_host_handlers(
            secure_session_config(request.model.as_ref(), &request.system_instructions),
            bridge.clone(),
        );
        let session = client
            .create_session(config)
            .await
            .map_err(|_| provider_error("copilot-session-create-failed"))?;
        Ok(Box::new(CopilotSession::new(session, bridge)))
    }
    async fn resume_session(
        &self,
        request: ResumeProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError> {
        let client = self.client().await?;
        if request.continuation.provider != self.identity().id {
            return Err(provider_error("copilot-continuation-provider-mismatch"));
        }
        let bridge = Arc::new(SessionHostBridge::new(
            self.host.clone(),
            request.session_id,
            self.config
                .runtime_dir
                .join("sessions")
                .join(request.session_id.to_string()),
        ));
        let config = secure_resume_config(
            request.continuation.opaque_id,
            request.model.as_ref(),
            bridge.clone(),
        );
        let session = client
            .resume_session(config)
            .await
            .map_err(|_| provider_error("copilot-session-resume-failed"))?;
        Ok(Box::new(CopilotSession::new(session, bridge)))
    }
    async fn shutdown(&self) -> Result<(), WispError> {
        let client = self.client.write().await.take();
        if let Some(client) = client {
            timeout(SHUTDOWN_TIMEOUT, client.stop())
                .await
                .map_err(|_| provider_error("copilot-stop-timeout"))?
                .map_err(|_| provider_error("copilot-stop-failed"))?;
        }
        *self.status.write().await = ProviderStatus::Unavailable;
        Ok(())
    }
}

fn secure_session_config(model: Option<&ModelId>, additional_instructions: &str) -> SessionConfig {
    let instructions = if additional_instructions.trim().is_empty() {
        WISP_SYSTEM_INSTRUCTIONS.to_owned()
    } else {
        format!(
            "{WISP_SYSTEM_INSTRUCTIONS}\n\n{}",
            additional_instructions.trim()
        )
    };
    let mut config = SessionConfig::default()
        .with_client_name("WISP")
        .with_streaming(true)
        .with_reasoning_summary(ReasoningSummary::None)
        .with_system_message(
            SystemMessageConfig::new()
                .with_mode("replace")
                .with_content(instructions),
        )
        .with_available_tools(Vec::<String>::new())
        .with_canvases(Vec::new())
        .with_request_canvas_renderer(false)
        .with_request_extensions(false)
        .with_enable_config_discovery(false)
        .with_enable_on_demand_instruction_discovery(false)
        .with_enable_file_hooks(false)
        .with_enable_host_git_operations(false)
        .with_enable_session_store(false)
        .with_enable_skills(false)
        .with_enable_mcp_apps(false)
        .with_enable_session_telemetry(false)
        .with_mcp_servers(HashMap::new())
        .with_custom_agents(Vec::new())
        .with_infinite_sessions(
            github_copilot_sdk::InfiniteSessionConfig::new().with_enabled(false),
        )
        .with_remote_session(github_copilot_sdk::rpc::RemoteSessionMode::Off)
        .with_include_sub_agent_streaming_events(false)
        .with_skip_custom_instructions(true)
        .with_custom_agents_local_only(true)
        .with_coauthor_enabled(false)
        .with_manage_schedule_enabled(false)
        .with_memory(github_copilot_sdk::MemoryConfiguration::disabled());
    config.hooks = Some(false);
    if let Some(model) = model {
        config = config.with_model(model.0.clone());
    }
    config
}

fn secure_resume_config(
    provider_session_id: String,
    model: Option<&ModelId>,
    bridge: Arc<SessionHostBridge>,
) -> ResumeSessionConfig {
    let mut config = ResumeSessionConfig::new(provider_session_id.into())
        .with_client_name("WISP")
        .with_streaming(true)
        .with_reasoning_summary(ReasoningSummary::None)
        .with_system_message(
            SystemMessageConfig::new()
                .with_mode("replace")
                .with_content(WISP_SYSTEM_INSTRUCTIONS),
        )
        .with_available_tools(Vec::<String>::new())
        .with_canvases(Vec::new())
        .with_request_canvas_renderer(false)
        .with_request_extensions(false)
        .with_enable_config_discovery(false)
        .with_enable_on_demand_instruction_discovery(false)
        .with_enable_file_hooks(false)
        .with_enable_host_git_operations(false)
        .with_enable_session_store(false)
        .with_enable_skills(false)
        .with_enable_mcp_apps(false)
        .with_enable_session_telemetry(false)
        .with_mcp_servers(HashMap::new())
        .with_custom_agents(Vec::new())
        .with_infinite_sessions(
            github_copilot_sdk::InfiniteSessionConfig::new().with_enabled(false),
        )
        .with_remote_session(github_copilot_sdk::rpc::RemoteSessionMode::Off)
        .with_include_sub_agent_streaming_events(false)
        .with_skip_custom_instructions(true)
        .with_custom_agents_local_only(true)
        .with_coauthor_enabled(false)
        .with_manage_schedule_enabled(false)
        .with_memory(github_copilot_sdk::MemoryConfiguration::disabled())
        .with_tools(wisp_tools(&bridge))
        .with_session_fs_provider(bridge.clone())
        .with_permission_handler(bridge.clone())
        .with_elicitation_handler(bridge.clone())
        .with_user_input_handler(bridge);
    config.hooks = Some(false);
    if let Some(model) = model {
        config = config.with_model(model.0.clone());
    }
    config
}

struct SessionHostBridge {
    host: Arc<dyn CopilotHost>,
    app_session: SessionId,
    state_dir: PathBuf,
    current_operation: RwLock<Option<OperationId>>,
    call_ids: Mutex<HashMap<String, ToolCallId>>,
}

impl SessionHostBridge {
    fn new(host: Arc<dyn CopilotHost>, app_session: SessionId, state_dir: PathBuf) -> Self {
        Self {
            host,
            app_session,
            state_dir,
            current_operation: RwLock::new(None),
            call_ids: Mutex::new(HashMap::new()),
        }
    }
    fn call_id(&self, external: &str) -> ToolCallId {
        *self
            .call_ids
            .lock()
            .expect("Copilot call map poisoned")
            .entry(external.to_owned())
            .or_default()
    }
    async fn operation(&self) -> Result<OperationId, WispError> {
        self.current_operation
            .read()
            .await
            .as_ref()
            .copied()
            .ok_or_else(|| {
                WispError::safe(
                    WispErrorKind::InvalidProviderEvent,
                    "GitHub Copilot requested an action without an active WISP request.",
                    "copilot-handler-without-operation",
                )
            })
    }
    fn state_path(&self, relative: &str) -> Result<PathBuf, FsError> {
        let relative = Path::new(relative.trim_start_matches('/'));
        if relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
        {
            return Err(fs_error("invalid session-state path"));
        }
        Ok(self.state_dir.join(relative))
    }
}

struct WispToolHandler {
    bridge: Arc<SessionHostBridge>,
    kind: ToolKind,
}

#[async_trait]
impl ToolHandler for WispToolHandler {
    async fn call(
        &self,
        invocation: ToolInvocation,
    ) -> Result<github_copilot_sdk::ToolResult, github_copilot_sdk::Error> {
        let result = match self.bridge.operation().await {
            Ok(operation) => {
                self.bridge
                    .host
                    .execute_tool(
                        self.bridge.app_session,
                        operation,
                        self.bridge.call_id(&invocation.tool_call_id),
                        self.kind.clone(),
                        invocation.arguments,
                    )
                    .await
            }
            Err(error) => wisp_domain::ToolResult {
                success: false,
                value: serde_json::json!({"error_kind": error.kind.to_string()}),
                safe_message: error.summary,
            },
        };
        Ok(github_copilot_sdk::ToolResult::Text(
            serde_json::json!({
                "success": result.success,
                "message": result.safe_message,
                "value": result.value,
            })
            .to_string(),
        ))
    }
}

fn wisp_tools(bridge: &Arc<SessionHostBridge>) -> Vec<Tool> {
    let definitions = [
        (
            "wisp_list_resources",
            "List a directory inside the active WISP workspace.",
            ToolKind::ListResources,
            serde_json::json!({
                "type":"object",
                "properties":{"path":{"type":["string","null"]}},
                "additionalProperties":false
            }),
        ),
        (
            "wisp_read_resource",
            "Read bounded UTF-8 text from the active WISP workspace.",
            ToolKind::ReadResource,
            serde_json::json!({
                "type":"object",
                "properties":{"path":{"type":"string"}},
                "required":["path"],
                "additionalProperties":false
            }),
        ),
        (
            "wisp_search_resources",
            "Search resource names and workspace-relative paths.",
            ToolKind::SearchResources,
            serde_json::json!({
                "type":"object",
                "properties":{"query":{"type":"string"}},
                "required":["query"],
                "additionalProperties":false
            }),
        ),
        (
            "wisp_propose_write",
            "Create an immutable exact-content workspace write proposal without mutating files.",
            ToolKind::ProposeWrite,
            serde_json::json!({
                "type":"object",
                "properties":{
                    "path":{"type":"string"},
                    "content":{"type":"string"},
                    "base_digest":{"type":["string","null"]}
                },
                "required":["path","content"],
                "additionalProperties":false
            }),
        ),
        (
            "wisp_apply_approved_write",
            "Apply only the exact immutable WISP write proposal named by an active approval.",
            ToolKind::ApplyApprovedWrite,
            serde_json::json!({
                "type":"object",
                "properties":{
                    "proposal":{"type":"object"}
                },
                "required":["proposal"],
                "additionalProperties":false
            }),
        ),
    ];
    definitions
        .into_iter()
        .map(|(name, description, kind, parameters)| {
            Tool::new(name)
                .with_description(description)
                .with_parameters(parameters)
                .with_handler(Arc::new(WispToolHandler {
                    bridge: bridge.clone(),
                    kind,
                }))
        })
        .collect()
}

#[async_trait]
impl PermissionHandler for SessionHostBridge {
    async fn handle(
        &self,
        _: github_copilot_sdk::types::SessionId,
        request_id: github_copilot_sdk::types::RequestId,
        data: PermissionRequestData,
    ) -> PermissionResult {
        let Ok(operation) = self.operation().await else {
            return PermissionResult::user_not_available();
        };
        let external_call = data.tool_call_id.as_deref().unwrap_or(request_id.as_ref());
        let decision = self
            .host
            .request_permission(
                self.app_session,
                operation,
                self.call_id(external_call),
                serde_json::to_value(data).unwrap_or_default(),
            )
            .await;
        match decision {
            ApprovalDecision::Reject => PermissionResult::reject(None::<String>),
            ApprovalDecision::AllowOnce | ApprovalDecision::AllowForSession => {
                PermissionResult::approve_once()
            }
        }
    }
}

#[async_trait]
impl ElicitationHandler for SessionHostBridge {
    async fn handle(
        &self,
        _: github_copilot_sdk::types::SessionId,
        _: github_copilot_sdk::types::RequestId,
        request: ElicitationRequest,
    ) -> ElicitationResult {
        let Some(schema) = request.requested_schema else {
            return ElicitationResult {
                action: "cancel".into(),
                content: None,
            };
        };
        let Ok(operation) = self.operation().await else {
            return ElicitationResult {
                action: "cancel".into(),
                content: None,
            };
        };
        match self
            .host
            .request_form(self.app_session, operation, request.message, schema)
            .await
        {
            Some(content) => ElicitationResult {
                action: "accept".into(),
                content: Some(content),
            },
            None => ElicitationResult {
                action: "cancel".into(),
                content: None,
            },
        }
    }
}

#[async_trait]
impl UserInputHandler for SessionHostBridge {
    async fn handle(
        &self,
        _: github_copilot_sdk::types::SessionId,
        question: String,
        choices: Option<Vec<String>>,
        allow_freeform: Option<bool>,
    ) -> Option<UserInputResponse> {
        let operation = self.operation().await.ok()?;
        let choices = choices.unwrap_or_default();
        let was_freeform = allow_freeform.unwrap_or(false) && choices.is_empty();
        self.host
            .request_question(
                self.app_session,
                operation,
                question,
                choices,
                allow_freeform.unwrap_or(false),
            )
            .await
            .map(|answer| UserInputResponse {
                answer,
                was_freeform,
            })
    }
}

enum DelegatedPath {
    Workspace(Option<ResourcePath>),
    State(String),
}

fn delegated_path(path: &str) -> Result<DelegatedPath, FsError> {
    let normalized = path.replace('\\', "/");
    if normalized == "/workspace" || normalized == "/workspace/" {
        return Ok(DelegatedPath::Workspace(None));
    }
    if let Some(relative) = normalized.strip_prefix("/workspace/") {
        return ResourcePath::parse(relative)
            .map(|path| DelegatedPath::Workspace(Some(path)))
            .map_err(|_| fs_error("workspace path is outside the active root"));
    }
    if normalized == "/state" || normalized == "/state/" {
        return Ok(DelegatedPath::State(String::new()));
    }
    if let Some(relative) = normalized.strip_prefix("/state/") {
        return Ok(DelegatedPath::State(relative.to_owned()));
    }
    Err(fs_error("path is outside WISP session filesystem roots"))
}

fn fs_error(message: &'static str) -> FsError {
    FsError::with_message(FsErrorKind::Other, message)
}

#[async_trait]
impl SessionFsProvider for SessionHostBridge {
    async fn read_file(&self, path: &str) -> Result<String, FsError> {
        match delegated_path(path)? {
            DelegatedPath::Workspace(Some(path)) => self
                .host
                .read_workspace_text(
                    self.app_session,
                    self.operation()
                        .await
                        .map_err(|_| fs_error("workspace read has no active operation"))?,
                    path,
                )
                .await
                .map_err(|_| fs_error("workspace read was denied or failed")),
            DelegatedPath::Workspace(None) => Err(fs_error("cannot read a directory")),
            DelegatedPath::State(relative) => {
                tokio::fs::read_to_string(self.state_path(&relative)?)
                    .await
                    .map_err(FsError::from)
            }
        }
    }

    async fn write_file(&self, path: &str, content: &str, _: Option<i64>) -> Result<(), FsError> {
        match delegated_path(path)? {
            DelegatedPath::Workspace(Some(path)) => {
                let operation = self
                    .operation()
                    .await
                    .map_err(|_| fs_error("workspace write has no active operation"))?;
                self.host
                    .apply_workspace_write(self.app_session, operation, path, content.to_owned())
                    .await
                    .map_err(|_| fs_error("workspace write was denied or failed"))
            }
            DelegatedPath::Workspace(None) => Err(fs_error("cannot write workspace root")),
            DelegatedPath::State(relative) => {
                let target = self.state_path(&relative)?;
                if let Some(parent) = target.parent() {
                    tokio::fs::create_dir_all(parent)
                        .await
                        .map_err(FsError::from)?;
                }
                tokio::fs::write(target, content)
                    .await
                    .map_err(FsError::from)
            }
        }
    }

    async fn append_file(
        &self,
        path: &str,
        content: &str,
        mode: Option<i64>,
    ) -> Result<(), FsError> {
        let existing = self.read_file(path).await.unwrap_or_default();
        self.write_file(path, &format!("{existing}{content}"), mode)
            .await
    }

    async fn exists(&self, path: &str) -> Result<bool, FsError> {
        match delegated_path(path)? {
            DelegatedPath::Workspace(None) => Ok(true),
            DelegatedPath::Workspace(Some(path)) => self
                .host
                .workspace_exists(path)
                .await
                .map_err(|_| fs_error("workspace metadata check failed")),
            DelegatedPath::State(relative) => Ok(self.state_path(&relative)?.exists()),
        }
    }

    async fn stat(&self, path: &str) -> Result<FileInfo, FsError> {
        let timestamp = OffsetDateTime::now_utc().to_string();
        match delegated_path(path)? {
            DelegatedPath::Workspace(None) => {
                Ok(FileInfo::new(false, true, 0, &timestamp, &timestamp))
            }
            DelegatedPath::Workspace(Some(path)) => {
                if !self
                    .host
                    .workspace_exists(path.clone())
                    .await
                    .map_err(|_| fs_error("workspace metadata check failed"))?
                {
                    return Err(FsError::from(FsErrorKind::NotFound(path.to_string())));
                }
                let is_directory = self.host.list_workspace(Some(path.clone())).await.is_ok();
                Ok(FileInfo::new(
                    !is_directory,
                    is_directory,
                    0,
                    &timestamp,
                    &timestamp,
                ))
            }
            DelegatedPath::State(relative) => {
                let metadata = tokio::fs::metadata(self.state_path(&relative)?)
                    .await
                    .map_err(FsError::from)?;
                Ok(FileInfo::new(
                    metadata.is_file(),
                    metadata.is_dir(),
                    metadata.len() as i64,
                    &timestamp,
                    &timestamp,
                ))
            }
        }
    }

    async fn readdir(&self, path: &str) -> Result<Vec<String>, FsError> {
        Ok(self
            .readdir_with_types(path)
            .await?
            .into_iter()
            .map(|entry| entry.name)
            .collect())
    }

    async fn readdir_with_types(&self, path: &str) -> Result<Vec<DirEntry>, FsError> {
        match delegated_path(path)? {
            DelegatedPath::Workspace(path) => self
                .host
                .list_workspace(path)
                .await
                .map(|entries| {
                    entries
                        .into_iter()
                        .map(|entry| {
                            DirEntry::new(
                                entry.name,
                                if entry.is_directory {
                                    DirEntryKind::Directory
                                } else {
                                    DirEntryKind::File
                                },
                            )
                        })
                        .collect()
                })
                .map_err(|_| fs_error("workspace directory listing failed")),
            DelegatedPath::State(relative) => {
                let mut reader = tokio::fs::read_dir(self.state_path(&relative)?)
                    .await
                    .map_err(FsError::from)?;
                let mut entries = Vec::new();
                while let Some(entry) = reader.next_entry().await.map_err(FsError::from)? {
                    let kind = entry.file_type().await.map_err(FsError::from)?;
                    entries.push(DirEntry::new(
                        entry.file_name().to_string_lossy(),
                        if kind.is_dir() {
                            DirEntryKind::Directory
                        } else {
                            DirEntryKind::File
                        },
                    ));
                }
                Ok(entries)
            }
        }
    }

    async fn mkdir(&self, path: &str, _: bool, _: Option<i64>) -> Result<(), FsError> {
        match delegated_path(path)? {
            DelegatedPath::State(relative) => {
                tokio::fs::create_dir_all(self.state_path(&relative)?)
                    .await
                    .map_err(FsError::from)
            }
            DelegatedPath::Workspace(_) => {
                Err(fs_error("workspace directory creation is disabled"))
            }
        }
    }

    async fn rm(&self, path: &str, recursive: bool, force: bool) -> Result<(), FsError> {
        let DelegatedPath::State(relative) = delegated_path(path)? else {
            return Err(fs_error("workspace delete is disabled"));
        };
        let target = self.state_path(&relative)?;
        if !target.exists() && force {
            return Ok(());
        }
        let metadata = tokio::fs::metadata(&target).await.map_err(FsError::from)?;
        if metadata.is_dir() {
            if recursive {
                tokio::fs::remove_dir_all(target)
                    .await
                    .map_err(FsError::from)
            } else {
                tokio::fs::remove_dir(target).await.map_err(FsError::from)
            }
        } else {
            tokio::fs::remove_file(target).await.map_err(FsError::from)
        }
    }

    async fn rename(&self, src: &str, dest: &str) -> Result<(), FsError> {
        let (DelegatedPath::State(src), DelegatedPath::State(dest)) =
            (delegated_path(src)?, delegated_path(dest)?)
        else {
            return Err(fs_error("workspace move is disabled"));
        };
        tokio::fs::rename(self.state_path(&src)?, self.state_path(&dest)?)
            .await
            .map_err(FsError::from)
    }
}

fn configure_host_handlers(config: SessionConfig, bridge: Arc<SessionHostBridge>) -> SessionConfig {
    config
        .with_tools(wisp_tools(&bridge))
        .with_session_fs_provider(bridge.clone())
        .with_permission_handler(bridge.clone())
        .with_elicitation_handler(bridge.clone())
        .with_user_input_handler(bridge)
}

struct CopilotSession {
    session: Arc<github_copilot_sdk::session::Session>,
    reference: ProviderSessionRef,
    bridge: Arc<SessionHostBridge>,
}
impl CopilotSession {
    fn new(session: github_copilot_sdk::session::Session, bridge: Arc<SessionHostBridge>) -> Self {
        let reference = ProviderSessionRef {
            provider: ProviderId::new("github-copilot").expect("static provider ID"),
            opaque_id: session.id().to_string(),
        };
        Self {
            session: Arc::new(session),
            reference,
            bridge,
        }
    }
}

#[async_trait]
impl AgentSession for CopilotSession {
    fn provider_session_ref(&self) -> ProviderSessionRef {
        self.reference.clone()
    }
    async fn start_operation(
        &self,
        request: AgentRequest,
        sink: AgentEventSink,
    ) -> Result<OperationHandle, WispError> {
        *self.bridge.current_operation.write().await = Some(request.operation_id);
        let mut subscription = self.session.subscribe();
        let operation = request.operation_id;
        let bridge = self.bridge.clone();
        tokio::spawn(async move {
            while let Ok(event) = subscription.recv().await {
                let terminal = event.event_type == "session.idle"
                    || event.event_type == "session.error"
                    || event.event_type == "abort";
                if let Some(mapped) = map_session_event(operation, &event) {
                    sink(mapped);
                }
                if terminal {
                    *bridge.current_operation.write().await = None;
                    break;
                }
            }
        });
        let mut prompt = request.text;
        if !request.selected_resources.is_empty() {
            prompt.push_str("\n\nExplicit selected resource context (workspace-relative paths):\n");
            for path in request.selected_resources {
                prompt.push_str("- ");
                prompt.push_str(path.as_str());
                prompt.push('\n');
            }
        }
        self.session
            .send(prompt)
            .await
            .map_err(|_| provider_error("copilot-send-failed"))?;
        Ok(OperationHandle {
            operation_id: operation,
        })
    }
    async fn cancel(&self, _: OperationId) -> Result<(), WispError> {
        let result = timeout(SHUTDOWN_TIMEOUT, self.session.abort())
            .await
            .map_err(|_| provider_error("copilot-abort-timeout"))?
            .map_err(|_| provider_error("copilot-abort-failed"));
        *self.bridge.current_operation.write().await = None;
        result
    }
    async fn disconnect(&self) -> Result<(), WispError> {
        let result = timeout(SHUTDOWN_TIMEOUT, self.session.disconnect())
            .await
            .map_err(|_| provider_error("copilot-disconnect-timeout"))?
            .map_err(|_| provider_error("copilot-disconnect-failed"));
        *self.bridge.current_operation.write().await = None;
        result
    }
}

pub fn map_session_event(
    operation_id: OperationId,
    event: &github_copilot_sdk::SessionEvent,
) -> Option<AgentEvent> {
    match event.event_type.as_str() {
        "assistant.reasoning" | "assistant.reasoning_delta" | "assistant.intent" => None,
        "assistant.message_delta" => event
            .data
            .get("deltaContent")
            .and_then(serde_json::Value::as_str)
            .map(|text| AgentEvent::TextDelta {
                operation_id,
                text: text.to_owned(),
            }),
        "assistant.message" => event
            .data
            .get("content")
            .and_then(serde_json::Value::as_str)
            .map(|content| AgentEvent::MessageCompleted {
                operation_id,
                content: content.to_owned(),
            }),
        "session.idle" | "assistant.idle" => Some(AgentEvent::Completed { operation_id }),
        "abort" => Some(AgentEvent::Cancelled { operation_id }),
        "session.error" | "model.call_failure" => Some(AgentEvent::Failed {
            operation_id,
            error: provider_error("copilot-provider-event-failed"),
        }),
        _ => Some(AgentEvent::ActivityReported {
            operation_id,
            entry: ActivityEntry {
                schema_version: 1,
                id: ActivityId::new(),
                timestamp: OffsetDateTime::now_utc(),
                severity: ActivitySeverity::Information,
                category: ActivityCategory::Diagnostic,
                session_id: None,
                operation_id: Some(operation_id),
                provider: ProviderId::new("github-copilot").ok(),
                summary: "GitHub Copilot reported an unsupported event; WISP ignored it safely."
                    .into(),
                details: Some(serde_json::json!({"event_type": event.event_type})),
                security_relevant: false,
            },
        }),
    }
}

fn provider_error(code: &str) -> WispError {
    WispError::safe(
        WispErrorKind::ProviderUnavailable,
        "GitHub Copilot is unavailable. Check authentication and provider status, then try again.",
        code,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_options_are_empty_mode_stdio_and_remove_unrelated_secrets() {
        unsafe {
            std::env::set_var("OPENAI_API_KEY", "secret");
        }
        let config = CopilotConfig {
            runtime_dir: "/tmp/wisp-runtime".into(),
            cache_dir: "/tmp/wisp-cache".into(),
            cli_override: None,
            allow_development_environment_token: false,
        };
        let options = config.client_options();
        assert_eq!(options.mode, ClientMode::Empty);
        assert!(matches!(options.transport, Transport::Stdio));
        assert!(!options.enable_remote_sessions);
        assert!(options.telemetry.is_none());
        assert!(
            options
                .env_remove
                .iter()
                .any(|name| name == "OPENAI_API_KEY")
        );
        assert!(options.github_token.is_none());
        unsafe {
            std::env::remove_var("OPENAI_API_KEY");
        }
    }

    #[test]
    fn reasoning_is_dropped_and_unknown_events_are_redacted_diagnostics() {
        let operation = OperationId::new();
        let reasoning = github_copilot_sdk::SessionEvent {
            id: "1".into(),
            timestamp: "now".into(),
            parent_id: None,
            ephemeral: None,
            agent_id: None,
            debug_cli_received_at_ms: None,
            debug_ws_forwarded_at_ms: None,
            event_type: "assistant.reasoning_delta".into(),
            data: serde_json::json!({"deltaContent":"private"}),
        };
        assert!(map_session_event(operation, &reasoning).is_none());
        let unknown = github_copilot_sdk::SessionEvent {
            event_type: "future.active.event".into(),
            data: serde_json::json!({"token":"must-not-copy"}),
            ..reasoning
        };
        let mapped = map_session_event(operation, &unknown).unwrap();
        let encoded = serde_json::to_string(&mapped).unwrap();
        assert!(!encoded.contains("must-not-copy"));
    }

    #[test]
    fn protocol_mapping_preserves_correlation_and_terminal_semantics() {
        let operation = OperationId::new();
        let event = |event_type: &str, data: serde_json::Value| github_copilot_sdk::SessionEvent {
            id: "event".into(),
            timestamp: "now".into(),
            parent_id: None,
            ephemeral: None,
            agent_id: None,
            debug_cli_received_at_ms: None,
            debug_ws_forwarded_at_ms: None,
            event_type: event_type.into(),
            data,
        };
        assert!(matches!(
            map_session_event(
                operation,
                &event("assistant.message_delta", serde_json::json!({"deltaContent":"a"}))
            ),
            Some(AgentEvent::TextDelta { operation_id, text })
                if operation_id == operation && text == "a"
        ));
        assert!(matches!(
            map_session_event(operation, &event("session.idle", serde_json::json!({}))),
            Some(AgentEvent::Completed { operation_id }) if operation_id == operation
        ));
        assert!(matches!(
            map_session_event(operation, &event("abort", serde_json::json!({}))),
            Some(AgentEvent::Cancelled { operation_id }) if operation_id == operation
        ));
        let failure = map_session_event(
            operation,
            &event(
                "session.error",
                serde_json::json!({"token":"must-not-leak"}),
            ),
        )
        .unwrap();
        let encoded = serde_json::to_string(&failure).unwrap();
        assert!(!encoded.contains("must-not-leak"));
    }

    #[test]
    fn session_configuration_disables_ambient_surfaces() {
        let config = secure_session_config(None, "");
        assert_eq!(config.streaming, Some(true));
        assert_eq!(config.request_canvas_renderer, Some(false));
        assert_eq!(config.request_extensions, Some(false));
        assert_eq!(config.enable_config_discovery, Some(false));
        assert_eq!(config.enable_skills, Some(false));
        assert_eq!(config.enable_mcp_apps, Some(false));
        assert_eq!(config.enable_session_telemetry, Some(false));
        assert_eq!(config.available_tools, Some(vec![]));
        assert_eq!(config.enable_session_store, Some(false));
        assert_eq!(
            config.remote_session,
            Some(github_copilot_sdk::rpc::RemoteSessionMode::Off)
        );
        assert_eq!(
            config
                .infinite_sessions
                .as_ref()
                .and_then(|infinite| infinite.enabled),
            Some(false)
        );
        assert_eq!(config.hooks, Some(false));
    }

    #[test]
    fn resume_configuration_reasserts_wisp_confinement() {
        let session = SessionId::new();
        let state = std::env::temp_dir().join(format!("wisp-copilot-resume-{session}"));
        let bridge = Arc::new(SessionHostBridge::new(Arc::new(ClosedHost), session, state));
        let model = ModelId::new("model-a").unwrap();
        let config = secure_resume_config("opaque-session".into(), Some(&model), bridge);
        assert_eq!(config.model.as_deref(), Some("model-a"));
        assert_eq!(config.streaming, Some(true));
        assert_eq!(config.reasoning_summary, Some(ReasoningSummary::None));
        assert_eq!(config.available_tools, Some(vec![]));
        assert_eq!(config.request_canvas_renderer, Some(false));
        assert_eq!(config.enable_session_store, Some(false));
        assert_eq!(config.enable_skills, Some(false));
        assert_eq!(config.enable_mcp_apps, Some(false));
        assert_eq!(config.enable_session_telemetry, Some(false));
        assert!(config.system_message.is_some());
        assert!(config.memory.is_some());
        assert_eq!(config.hooks, Some(false));
        assert_eq!(config.tools.as_ref().map(Vec::len), Some(5));
    }

    #[tokio::test]
    async fn host_handlers_register_only_wisp_tools_and_confine_session_fs() {
        let session = SessionId::new();
        let state = std::env::temp_dir().join(format!("wisp-copilot-fs-{session}"));
        let bridge = Arc::new(SessionHostBridge::new(
            Arc::new(ClosedHost),
            session,
            state.clone(),
        ));
        let config = configure_host_handlers(secure_session_config(None, ""), bridge.clone());
        let names: Vec<_> = config
            .tools
            .as_ref()
            .expect("WISP tools")
            .iter()
            .map(|tool| tool.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "wisp_list_resources",
                "wisp_read_resource",
                "wisp_search_resources",
                "wisp_propose_write",
                "wisp_apply_approved_write",
            ]
        );
        assert!(config.permission_handler.is_some());
        assert!(config.elicitation_handler.is_some());
        assert!(config.user_input_handler.is_some());
        assert!(config.session_fs_provider.is_some());
        assert_eq!(
            bridge.call_id("external-call"),
            bridge.call_id("external-call")
        );
        assert_ne!(
            bridge.call_id("external-call"),
            bridge.call_id("other-call")
        );

        let (first, second) = tokio::join!(
            bridge.write_file("/state/a.txt", "a", None),
            bridge.write_file("/state/b.txt", "b", None),
        );
        first.unwrap();
        second.unwrap();
        assert_eq!(bridge.read_file("/state/a.txt").await.unwrap(), "a");
        assert!(
            bridge
                .write_file("/workspace/report.md", "blocked", None)
                .await
                .is_err()
        );
        assert!(bridge.read_file("/outside/data").await.is_err());
        let _ = std::fs::remove_dir_all(state);
    }
}
