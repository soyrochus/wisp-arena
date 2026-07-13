use std::collections::BTreeMap;
use wisp_domain::{
    ActivityEntry, ApprovalRequest, InteractionRequest, MessageRecord, ModelDescriptor, ModelId,
    OperationId, OperationState, ProviderId, ProviderIdentity, ProviderStatus, ResourcePath,
    SessionId, UiArtefact, WispError,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResourceView {
    pub path: ResourcePath,
    pub name: String,
    pub is_directory: bool,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecentWorkspaceView {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResourcePreviewView {
    Text {
        path: ResourcePath,
        media_type: String,
        size: u64,
        content: String,
    },
    Raster {
        path: ResourcePath,
        media_type: String,
        size: u64,
        bytes: Vec<u8>,
    },
    MetadataOnly {
        path: ResourcePath,
        size: u64,
        reason: String,
        provider_processing_available: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionView {
    pub id: SessionId,
    pub title: String,
    pub provider: ProviderId,
    pub model: Option<ModelId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderView {
    pub identity: ProviderIdentity,
    pub status: ProviderStatus,
    pub models: Vec<ModelDescriptor>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppEvent {
    WorkspaceOpened {
        name: String,
        path: String,
    },
    WorkspaceClosed,
    WorkspaceUnavailable {
        path: String,
    },
    RecentWorkspacesLoaded(Vec<RecentWorkspaceView>),
    ResourcesLoaded {
        directory: Option<ResourcePath>,
        entries: Vec<ResourceView>,
    },
    ResourcePreviewLoaded(ResourcePreviewView),
    ResourceSelectionChanged(Vec<ResourcePath>),
    SessionSelected(SessionId),
    SessionsLoaded(Vec<SessionView>),
    HistoryLoaded {
        messages: Vec<MessageRecord>,
        artefacts: Vec<UiArtefact>,
    },
    MessageAdded(MessageRecord),
    ArtefactUpserted(UiArtefact),
    ProvidersLoaded(Vec<ProviderView>),
    ProviderChanged {
        provider: ProviderId,
        model: Option<ModelId>,
        status: ProviderStatus,
    },
    OperationStateChanged {
        operation_id: OperationId,
        state: OperationState,
    },
    TextDelta {
        operation_id: OperationId,
        text: String,
    },
    AssistantMessageFinal {
        operation_id: OperationId,
        content: String,
        incomplete: bool,
    },
    ApprovalPending(ApprovalRequest),
    ApprovalResolved(ApprovalRequest),
    InteractionPending(InteractionRequest),
    InteractionResolved(InteractionRequest),
    Activity(ActivityEntry),
    ActivityCleared,
    Error(WispError),
    ThemeChanged(Theme),
    ResourcesVisibility(bool),
    ActivityVisibility(bool),
    ShutdownReady,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UiViewState {
    pub workspace: Option<(String, String)>,
    pub selected_resources: Vec<ResourcePath>,
    pub recent_workspaces: Vec<RecentWorkspaceView>,
    pub resource_directory: Option<ResourcePath>,
    pub resources: Vec<ResourceView>,
    pub resource_preview: Option<ResourcePreviewView>,
    pub sessions: Vec<SessionView>,
    pub providers: Vec<ProviderView>,
    pub messages: Vec<MessageRecord>,
    pub artefacts: Vec<UiArtefact>,
    pub active_session: Option<SessionId>,
    pub provider: Option<ProviderId>,
    pub model: Option<ModelId>,
    pub provider_status: ProviderStatus,
    pub active_operation: Option<(OperationId, OperationState)>,
    pub streamed_text: BTreeMap<OperationId, String>,
    pub pending_approvals: Vec<ApprovalRequest>,
    pub pending_interactions: Vec<InteractionRequest>,
    pub activity: Vec<ActivityEntry>,
    pub errors: Vec<WispError>,
    pub resources_visible: bool,
    pub activity_visible: bool,
    pub theme: Theme,
    pub shutdown_ready: bool,
}
impl Default for UiViewState {
    fn default() -> Self {
        Self {
            workspace: None,
            selected_resources: vec![],
            recent_workspaces: vec![],
            resource_directory: None,
            resources: vec![],
            resource_preview: None,
            sessions: vec![],
            providers: vec![],
            messages: vec![],
            artefacts: vec![],
            active_session: None,
            provider: None,
            model: None,
            provider_status: ProviderStatus::Unavailable,
            active_operation: None,
            streamed_text: BTreeMap::new(),
            pending_approvals: vec![],
            pending_interactions: vec![],
            activity: vec![],
            errors: vec![],
            resources_visible: true,
            activity_visible: false,
            theme: Theme::Light,
            shutdown_ready: false,
        }
    }
}

impl UiViewState {
    pub fn reduce(&mut self, event: AppEvent) {
        match event {
            AppEvent::WorkspaceOpened { name, path } => self.workspace = Some((name, path)),
            AppEvent::WorkspaceClosed => {
                self.workspace = None;
                self.selected_resources.clear();
                self.resources.clear();
                self.resource_preview = None;
                self.sessions.clear();
                self.messages.clear();
                self.artefacts.clear();
            }
            AppEvent::WorkspaceUnavailable { path } => self.errors.push(WispError::safe(
                wisp_domain::WispErrorKind::Workspace,
                format!("The workspace is unavailable: {path}"),
                "workspace-unavailable",
            )),
            AppEvent::RecentWorkspacesLoaded(recent) => self.recent_workspaces = recent,
            AppEvent::ResourcesLoaded { directory, entries } => {
                self.resource_directory = directory;
                self.resources = entries;
            }
            AppEvent::ResourcePreviewLoaded(preview) => self.resource_preview = Some(preview),
            AppEvent::ResourceSelectionChanged(paths) => self.selected_resources = paths,
            AppEvent::SessionSelected(id) => self.active_session = Some(id),
            AppEvent::SessionsLoaded(sessions) => self.sessions = sessions,
            AppEvent::HistoryLoaded {
                messages,
                artefacts,
            } => {
                self.messages = messages;
                self.artefacts = artefacts;
            }
            AppEvent::MessageAdded(message) => {
                if let Some(operation) = message.operation_id
                    && matches!(message.role, wisp_domain::MessageRole::Assistant)
                {
                    self.streamed_text.remove(&operation);
                }
                self.messages.push(message);
            }
            AppEvent::ArtefactUpserted(artefact) => {
                if let Some(existing) = self
                    .artefacts
                    .iter_mut()
                    .find(|candidate| candidate.id == artefact.id)
                {
                    if artefact.revision >= existing.revision {
                        *existing = artefact;
                    }
                } else {
                    self.artefacts.push(artefact);
                }
            }
            AppEvent::ProvidersLoaded(providers) => self.providers = providers,
            AppEvent::ProviderChanged {
                provider,
                model,
                status,
            } => {
                self.provider = Some(provider);
                self.model = model;
                self.provider_status = status;
            }
            AppEvent::OperationStateChanged {
                operation_id,
                state,
            } => {
                if state.is_terminal() {
                    self.active_operation = None;
                } else {
                    self.active_operation = Some((operation_id, state));
                }
            }
            AppEvent::TextDelta { operation_id, text } => self
                .streamed_text
                .entry(operation_id)
                .or_default()
                .push_str(&text),
            AppEvent::AssistantMessageFinal {
                operation_id,
                content,
                ..
            } => {
                self.streamed_text.insert(operation_id, content);
            }
            AppEvent::ApprovalPending(request) => self.pending_approvals.push(request),
            AppEvent::ApprovalResolved(request) => {
                self.pending_approvals
                    .retain(|candidate| candidate.id != request.id);
            }
            AppEvent::InteractionPending(request) => self.pending_interactions.push(request),
            AppEvent::InteractionResolved(request) => self
                .pending_interactions
                .retain(|candidate| candidate.id != request.id),
            AppEvent::Activity(entry) => {
                self.activity.push(entry);
                self.activity.sort_by_key(|entry| entry.timestamp);
            }
            AppEvent::ActivityCleared => self.activity.clear(),
            AppEvent::Error(error) => self.errors.push(error),
            AppEvent::ThemeChanged(theme) => self.theme = theme,
            AppEvent::ResourcesVisibility(value) => self.resources_visible = value,
            AppEvent::ActivityVisibility(value) => self.activity_visible = value,
            AppEvent::ShutdownReady => self.shutdown_ready = true,
        }
    }
}
