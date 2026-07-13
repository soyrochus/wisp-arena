use async_trait::async_trait;
use crossbeam_channel::{Receiver, RecvTimeoutError};
use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use time::OffsetDateTime;
use tokio::sync::RwLock;
use wisp_application::*;
use wisp_domain::*;
use wisp_persistence::*;
use wisp_provider_copilot::{CopilotConfig, CopilotHost, CopilotProvider, HostFsEntry};
use wisp_provider_mock::{MockProvider, MockScenario};
use wisp_ui_egui::WispApp;
use wisp_workspace::*;

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!(
        "../../../packaging/assets/wisp-icon.png"
    ))
    .ok()
    .map(Arc::new);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("WISP")
        .with_inner_size([1_180.0, 760.0])
        .with_min_inner_size([620.0, 520.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "WISP",
        native_options,
        Box::new(|creation| {
            let repaint_context = creation.egui_ctx.clone();
            let channels = AppChannels::new(Arc::new(move || repaint_context.request_repaint()));
            start_application_runtime(channels.command_receiver, channels.event_sender);
            Ok(Box::new(WispApp::new(
                channels.command_sender,
                channels.event_receiver,
            )))
        }),
    )
}

fn start_application_runtime(commands: Receiver<AppCommand>, events: AppEventSender) {
    thread::Builder::new()
        .name("wisp-application-runtime".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .thread_name("wisp-worker")
                .build()
                .expect("create WISP Tokio runtime");
            runtime.block_on(run_application(commands, events));
        })
        .expect("start WISP application runtime");
}

struct ActiveWorkspace {
    workspace_id: WorkspaceId,
    session: SessionRecord,
    gateway: Arc<LocalWorkspaceGateway>,
    watcher: Option<WorkspaceWatcher>,
}

async fn run_application(commands: Receiver<AppCommand>, events: AppEventSender) {
    let paths = AppPaths::resolve().unwrap_or_else(|_| AppPaths::under(".wisp-local"));
    let store = match SessionStore::new(paths.clone()) {
        Ok(store) => store,
        Err(error) => {
            let _ = events.send_control(AppEvent::Error(WispError::safe(
                WispErrorKind::Persistence,
                "WISP could not initialize local history. Workspace files remain unchanged.",
                error.to_string(),
            )));
            return;
        }
    };
    let _log_guard = initialize_logging(&paths);
    let mut settings = store.load_settings().unwrap_or_default();
    let theme = match &settings.theme {
        ThemePreference::Dark => Theme::Dark,
        ThemePreference::System | ThemePreference::Light => Theme::Light,
    };
    let _ = events.send_control(AppEvent::ThemeChanged(theme));
    let _ = events.send_control(AppEvent::ResourcesVisibility(settings.resources_visible));
    let _ = events.send_control(AppEvent::ActivityVisibility(settings.activity_visible));
    let mock = Arc::new(MockProvider::new(MockScenario::Stream));
    let _ = mock.start().await;
    let guard = Arc::new(OperationGuard::default());
    let approvals = Arc::new(ApprovalBroker::default());
    let interactions = Arc::new(InteractionBroker::default());
    let gateway_slot: Arc<RwLock<Option<Arc<LocalWorkspaceGateway>>>> = Arc::new(RwLock::new(None));
    let tool_broker = Arc::new(ToolBroker::new(
        Arc::new(WorkspaceTools(gateway_slot.clone())),
        approvals.clone(),
    ));
    let copilot_host = Arc::new(DesktopCopilotHost {
        gateway: gateway_slot.clone(),
        tools: tool_broker.clone(),
        approvals: approvals.clone(),
        interactions: interactions.clone(),
        events: events.clone(),
        store: store.clone(),
        session_workspaces: Mutex::new(HashMap::new()),
    });
    let copilot = Arc::new(CopilotProvider::with_host(
        CopilotConfig {
            runtime_dir: paths.runtime.join("copilot"),
            cache_dir: paths.cache.join("copilot-cli"),
            cli_override: std::env::var_os("WISP_COPILOT_CLI").map(Into::into),
            allow_development_environment_token: cfg!(debug_assertions),
        },
        copilot_host.clone(),
    ));
    let mock_models = mock.list_models().await.unwrap_or_default();
    let mock_id = mock.identity().id;
    let copilot_id = copilot.identity().id;
    let mut selected_provider = settings
        .recent_provider
        .clone()
        .filter(|provider| provider == &mock_id || provider == &copilot_id)
        .unwrap_or_else(|| mock_id.clone());
    let mut selected_model = settings
        .recent_model
        .clone()
        .or_else(|| mock_models.first().map(|model| model.id.clone()));
    let _ = events.send_control(AppEvent::ProvidersLoaded(vec![
        ProviderView {
            identity: mock.identity(),
            status: ProviderStatus::Ready,
            models: mock_models.clone(),
        },
        ProviderView {
            identity: copilot.identity(),
            status: ProviderStatus::Unavailable,
            models: vec![],
        },
    ]));
    let _ = events.send_control(AppEvent::ProviderChanged {
        provider: selected_provider.clone(),
        model: selected_model.clone(),
        status: if selected_provider == mock_id {
            ProviderStatus::Ready
        } else {
            ProviderStatus::Unavailable
        },
    });

    let mut active: Option<ActiveWorkspace> = None;
    let mut provider_session: Option<Arc<dyn AgentSession>> = None;
    let mut selected_resources = Vec::<ResourcePath>::new();
    emit_recent_workspaces(&store, &events);
    if let Ok(state) = store.load_app_state()
        && let Some(last) = state.last_workspace
    {
        open_workspace(&last.path, &store, &events, &gateway_slot, &mut active).await;
        if let Some(restored) = &active {
            copilot_host.register_session(restored.workspace_id, restored.session.id);
            selected_provider = restored.session.provider.clone();
            selected_model = restored.session.model.clone();
            let _ = events.send_control(AppEvent::ProviderChanged {
                provider: selected_provider.clone(),
                model: selected_model.clone(),
                status: if selected_provider == mock_id {
                    ProviderStatus::Ready
                } else {
                    ProviderStatus::Unavailable
                },
            });
        }
    }
    loop {
        let command = match commands.recv_timeout(Duration::from_millis(50)) {
            Ok(command) => command,
            Err(RecvTimeoutError::Timeout) => {
                let invalidated = active
                    .as_mut()
                    .and_then(|active| active.watcher.as_mut())
                    .is_some_and(WorkspaceWatcher::poll_invalidated);
                if invalidated && let Some(active) = &active {
                    emit_resources(active, None, None, &events).await;
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match command {
            AppCommand::OpenWorkspace => {
                if guard.active().is_some() {
                    emit_plain_error(
                        &events,
                        "Finish or cancel the active request before switching workspaces.",
                        "workspace-switch-active",
                    );
                    continue;
                }
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose a WISP workspace")
                    .pick_folder()
                {
                    open_workspace(&path, &store, &events, &gateway_slot, &mut active).await;
                    if let Some(active) = &active {
                        copilot_host.register_session(active.workspace_id, active.session.id);
                    }
                    provider_session = None;
                    selected_resources.clear();
                }
            }
            AppCommand::OpenWorkspacePath(path) => {
                if guard.active().is_some() {
                    emit_plain_error(
                        &events,
                        "Finish or cancel the active request before switching workspaces.",
                        "workspace-switch-active",
                    );
                    continue;
                }
                open_workspace(
                    Path::new(&path),
                    &store,
                    &events,
                    &gateway_slot,
                    &mut active,
                )
                .await;
                if let Some(active) = &active {
                    copilot_host.register_session(active.workspace_id, active.session.id);
                }
                provider_session = None;
                selected_resources.clear();
            }
            AppCommand::CloseWorkspace => {
                if guard.active().is_some() {
                    emit_plain_error(
                        &events,
                        "Finish or cancel the active request before closing the workspace.",
                        "workspace-close-active",
                    );
                    continue;
                }
                *gateway_slot.write().await = None;
                active = None;
                provider_session = None;
                selected_resources.clear();
                let _ = events.send_control(AppEvent::WorkspaceClosed);
            }
            AppCommand::RefreshWorkspace => {
                if let Some(active) = &active {
                    emit_resources(active, None, None, &events).await;
                }
            }
            AppCommand::ExpandResource(directory) => {
                if let Some(active) = &active {
                    emit_resources(active, directory, None, &events).await;
                }
            }
            AppCommand::FilterResources(query) => {
                if let Some(active) = &active {
                    emit_resources(
                        active,
                        None,
                        (!query.trim().is_empty()).then_some(query),
                        &events,
                    )
                    .await;
                }
            }
            AppCommand::PreviewResource(path) => {
                if let Some(active) = &active {
                    match active
                        .gateway
                        .preview(path, DEFAULT_READ_LIMIT, CancellationToken::new())
                        .await
                    {
                        Ok(Preview::Text {
                            path,
                            media_type,
                            size,
                            content,
                        }) => {
                            let _ = events.send_control(AppEvent::ResourcePreviewLoaded(
                                ResourcePreviewView::Text {
                                    path,
                                    media_type,
                                    size,
                                    content,
                                },
                            ));
                        }
                        Ok(Preview::RasterImage {
                            path,
                            media_type,
                            size,
                            bytes,
                        }) => {
                            let _ = events.send_control(AppEvent::ResourcePreviewLoaded(
                                ResourcePreviewView::Raster {
                                    path,
                                    media_type,
                                    size,
                                    bytes,
                                },
                            ));
                        }
                        Ok(Preview::MetadataOnly {
                            path,
                            size,
                            reason,
                            provider_processing_available,
                        }) => {
                            let _ = events.send_control(AppEvent::ResourcePreviewLoaded(
                                ResourcePreviewView::MetadataOnly {
                                    path,
                                    size,
                                    reason,
                                    provider_processing_available,
                                },
                            ));
                        }
                        Err(error) => emit_plain_error(
                            &events,
                            "That resource cannot be previewed safely.",
                            &error.to_string(),
                        ),
                    }
                }
            }
            AppCommand::SelectResource(path) => {
                if let Some(active) = &active
                    && active.gateway.workspace().resolve_existing(&path).is_ok()
                {
                    if !selected_resources.contains(&path) {
                        selected_resources.push(path);
                    }
                    let _ = events.send_control(AppEvent::ResourceSelectionChanged(
                        selected_resources.clone(),
                    ));
                }
            }
            AppCommand::RemoveContextResource(path) => {
                selected_resources.retain(|candidate| candidate != &path);
                let _ = events.send_control(AppEvent::ResourceSelectionChanged(
                    selected_resources.clone(),
                ));
            }
            AppCommand::CreateSession => {
                if guard.active().is_some() {
                    emit_plain_error(
                        &events,
                        "Finish or cancel the active request before creating a session.",
                        "session-create-active",
                    );
                    continue;
                }
                if let Some(active) = &mut active {
                    let mut record = new_session(active.workspace_id, selected_provider.clone());
                    record.model = selected_model.clone();
                    if store.create_session(&record).is_ok() {
                        active.session = record.clone();
                        copilot_host.register_session(active.workspace_id, record.id);
                        let mut state = store.load_app_state().unwrap_or_default();
                        state.schema_version = 1;
                        state.last_session = Some(record.id);
                        let _ = store.save_app_state(&state);
                        provider_session = None;
                        let _ = events.send_control(AppEvent::SessionSelected(record.id));
                        emit_session_projection(active, &store, &events);
                    }
                }
            }
            AppCommand::SelectSession(id) => {
                if guard.active().is_some() {
                    emit_plain_error(
                        &events,
                        "Finish or cancel the active request before switching sessions.",
                        "session-switch-active",
                    );
                    continue;
                }
                if let Some(active) = &mut active {
                    match store.load_session(active.workspace_id, id) {
                        Ok(session) => {
                            active.session = session;
                            copilot_host.register_session(active.workspace_id, active.session.id);
                            selected_provider = active.session.provider.clone();
                            selected_model = active.session.model.clone();
                            provider_session = None;
                            let _ = events.send_control(AppEvent::SessionSelected(id));
                            emit_session_projection(active, &store, &events);
                            let _ = events.send_control(AppEvent::ProviderChanged {
                                provider: selected_provider.clone(),
                                model: selected_model.clone(),
                                status: if selected_provider == mock_id {
                                    ProviderStatus::Ready
                                } else {
                                    copilot.status().await
                                },
                            });
                        }
                        Err(_) => emit_plain_error(
                            &events,
                            "That session could not be opened. Other sessions remain available.",
                            "session-load-failed",
                        ),
                    }
                }
            }
            AppCommand::RenameSession(id, title) => {
                if let Some(active) = &mut active
                    && store
                        .rename_session(active.workspace_id, id, title.clone())
                        .is_ok()
                    && active.session.id == id
                {
                    active.session.title = title;
                    emit_session_projection(active, &store, &events);
                }
            }
            AppCommand::DeleteSession(_) => {
                emit_plain_error(
                    &events,
                    "Confirm session deletion in the session menu before removing local history.",
                    "session-delete-confirmation-required",
                );
            }
            AppCommand::ConfirmDeleteSession(id) => {
                if let Some(active) = &active {
                    if active.session.id == id {
                        emit_plain_error(
                            &events,
                            "Select or create another session before deleting this one.",
                            "active-session-delete",
                        );
                    } else if store.delete_session(active.workspace_id, id, true).is_ok() {
                        emit_session_projection(active, &store, &events);
                    }
                }
            }
            AppCommand::SelectProvider(provider) if provider == copilot.identity().id => {
                if guard.active().is_some() {
                    emit_plain_error(
                        &events,
                        "Finish or cancel the active request before switching providers.",
                        "provider-switch-active",
                    );
                    continue;
                }
                selected_provider = provider.clone();
                selected_model = None;
                provider_session = None;
                let _ = events.send_control(AppEvent::ProviderChanged {
                    provider,
                    model: None,
                    status: ProviderStatus::Connecting,
                });
                match copilot.start().await {
                    Ok(()) => {
                        let models = copilot.list_models().await.unwrap_or_default();
                        let saved_model = settings.recent_model.clone();
                        selected_model = saved_model
                            .as_ref()
                            .filter(|saved| models.iter().any(|model| &model.id == *saved))
                            .cloned()
                            .or_else(|| models.first().map(|model| model.id.clone()));
                        if saved_model.is_some() && selected_model != saved_model {
                            let _ = events.send_control(AppEvent::Activity(ActivityEntry {
                                schema_version: 1,
                                id: ActivityId::new(),
                                timestamp: OffsetDateTime::now_utc(),
                                severity: ActivitySeverity::Warning,
                                category: ActivityCategory::Provider,
                                session_id: active.as_ref().map(|active| active.session.id),
                                operation_id: None,
                                provider: Some(copilot_id.clone()),
                                summary: "The saved Copilot model is no longer available; WISP selected an available model and kept the session history.".into(),
                                details: None,
                                security_relevant: false,
                            }));
                        }
                        settings.recent_provider = Some(selected_provider.clone());
                        settings.recent_model = selected_model.clone();
                        let _ = store.save_settings(&settings);
                        if let Some(active) = &mut active {
                            active.session.provider = selected_provider.clone();
                            active.session.model = selected_model.clone();
                            let _ = store.create_session(&active.session);
                        }
                        let _ = events.send_control(AppEvent::ProvidersLoaded(vec![
                            ProviderView {
                                identity: mock.identity(),
                                status: ProviderStatus::Ready,
                                models: mock_models.clone(),
                            },
                            ProviderView {
                                identity: copilot.identity(),
                                status: copilot.status().await,
                                models: models.clone(),
                            },
                        ]));
                        let _ = events.send_control(AppEvent::ProviderChanged {
                            provider: copilot.identity().id,
                            model: selected_model.clone(),
                            status: copilot.status().await,
                        });
                    }
                    Err(error) => {
                        let _ = events.send_control(AppEvent::Error(error));
                        let _ = events.send_control(AppEvent::ProviderChanged {
                            provider: copilot.identity().id,
                            model: None,
                            status: copilot.status().await,
                        });
                    }
                }
            }
            AppCommand::SelectProvider(provider) if provider == mock_id => {
                if guard.active().is_some() {
                    emit_plain_error(
                        &events,
                        "Finish or cancel the active request before switching providers.",
                        "provider-switch-active",
                    );
                    continue;
                }
                selected_provider = provider;
                selected_model = mock_models.first().map(|model| model.id.clone());
                provider_session = None;
                settings.recent_provider = Some(selected_provider.clone());
                settings.recent_model = selected_model.clone();
                let _ = store.save_settings(&settings);
                if let Some(active) = &mut active {
                    active.session.provider = selected_provider.clone();
                    active.session.model = selected_model.clone();
                    let _ = store.create_session(&active.session);
                }
                let _ = events.send_control(AppEvent::ProviderChanged {
                    provider: selected_provider.clone(),
                    model: selected_model.clone(),
                    status: ProviderStatus::Ready,
                });
            }
            AppCommand::SelectProvider(_) => emit_plain_error(
                &events,
                "That provider is not available in this WISP build.",
                "unknown-provider",
            ),
            AppCommand::SelectModel(model) => {
                if guard.active().is_some() {
                    emit_plain_error(
                        &events,
                        "Finish or cancel the active request before switching models.",
                        "model-switch-active",
                    );
                    continue;
                }
                selected_model = Some(model.clone());
                provider_session = None;
                settings.recent_model = Some(model.clone());
                let _ = store.save_settings(&settings);
                if let Some(active) = &mut active {
                    active.session.model = Some(model.clone());
                    let _ = store.create_session(&active.session);
                }
                let _ = events.send_control(AppEvent::ProviderChanged {
                    provider: selected_provider.clone(),
                    model: Some(model),
                    status: if selected_provider == mock_id {
                        ProviderStatus::Ready
                    } else {
                        copilot.status().await
                    },
                });
            }
            AppCommand::SendMessage {
                session_id,
                text,
                resources,
            } => {
                let Some(active_workspace) = &mut active else {
                    emit_plain_error(
                        &events,
                        "Choose a workspace before sending a request.",
                        "workspace-required",
                    );
                    continue;
                };
                if active_workspace.session.id != session_id {
                    emit_plain_error(
                        &events,
                        "The selected session changed. Review the request and send it again.",
                        "session-ownership-mismatch",
                    );
                    continue;
                }
                let operation_id = OperationId::new();
                if let Err(error) = guard.begin(operation_id) {
                    let _ = events.send_control(AppEvent::Error(error));
                    continue;
                }
                if store
                    .append_operation(
                        active_workspace.workspace_id,
                        session_id,
                        &OperationRecord {
                            schema_version: 1,
                            id: operation_id,
                            session_id,
                            provider: selected_provider.clone(),
                            model: selected_model.clone(),
                            started_at: OffsetDateTime::now_utc(),
                        },
                    )
                    .await
                    .is_err()
                {
                    let _ = guard.transition(OperationState::Failed);
                    emit_plain_error(
                        &events,
                        "The request could not be recorded safely, so it was not sent.",
                        "operation-persistence-failed",
                    );
                    continue;
                }
                let user_message = MessageRecord {
                    schema_version: 1,
                    id: MessageId::new(),
                    operation_id: Some(operation_id),
                    role: MessageRole::User,
                    content: text.clone(),
                    context: resources
                        .iter()
                        .cloned()
                        .map(|path| {
                            let resolved =
                                active_workspace.gateway.workspace().resolve_existing(&path);
                            ContextReference {
                                available: resolved.is_ok(),
                                path,
                                is_directory_focus: resolved.is_ok_and(|path| path.is_dir()),
                                disclosure: ContextDisclosure::Selected,
                            }
                        })
                        .collect(),
                    incomplete: false,
                    created_at: OffsetDateTime::now_utc(),
                };
                active_workspace.session.messages.push(user_message.clone());
                active_workspace.session.updated_at = OffsetDateTime::now_utc();
                if store.create_session(&active_workspace.session).is_err() {
                    let _ = guard.transition(OperationState::Failed);
                    emit_plain_error(
                        &events,
                        "The message could not be saved, so it was not sent.",
                        "message-persistence-failed",
                    );
                    continue;
                }
                let _ = events.send_control(AppEvent::MessageAdded(user_message));
                if provider_session.is_none() {
                    let create = CreateProviderSession {
                        session_id,
                        model: selected_model.clone(),
                        system_instructions: bounded_provider_instructions(
                            &active_workspace.session.messages,
                        ),
                    };
                    let created = if selected_provider == copilot_id {
                        if copilot.status().await != ProviderStatus::Ready {
                            Err(WispError::safe(
                                WispErrorKind::ProviderUnavailable,
                                "GitHub Copilot is not ready. Select it in the header and complete authentication first.",
                                "copilot-not-ready",
                            ))
                        } else if let Ok(record) =
                            store.load_provider(active_workspace.workspace_id, session_id)
                        {
                            match copilot
                                .resume_session(ResumeProviderSession {
                                    session_id,
                                    continuation: record.continuation,
                                    model: selected_model.clone(),
                                })
                                .await
                            {
                                Ok(session) => Ok(session),
                                Err(_) => {
                                    let entry = ActivityEntry {
                                        schema_version: 1,
                                        id: ActivityId::new(),
                                        timestamp: OffsetDateTime::now_utc(),
                                        severity: ActivitySeverity::Warning,
                                        category: ActivityCategory::Provider,
                                        session_id: Some(session_id),
                                        operation_id: Some(operation_id),
                                        provider: Some(copilot_id.clone()),
                                        summary: "The saved provider continuation expired; WISP created a new provider session with bounded canonical context replay.".into(),
                                        details: None,
                                        security_relevant: false,
                                    };
                                    let _ = events.send_control(AppEvent::Activity(entry));
                                    copilot.create_session(create).await
                                }
                            }
                        } else {
                            copilot.create_session(create).await
                        }
                    } else {
                        mock.create_session(create).await
                    };
                    match created {
                        Ok(session) => {
                            let reference = session.provider_session_ref();
                            let _ = store.save_provider(
                                active_workspace.workspace_id,
                                session_id,
                                &ProviderRecord {
                                    schema_version: 1,
                                    provider: selected_provider.clone(),
                                    sdk_version: if selected_provider == copilot_id {
                                        wisp_provider_copilot::SDK_VERSION.into()
                                    } else {
                                        env!("CARGO_PKG_VERSION").into()
                                    },
                                    model: selected_model.clone(),
                                    continuation: reference,
                                    updated_at: OffsetDateTime::now_utc(),
                                },
                            );
                            provider_session = Some(Arc::from(session));
                        }
                        Err(error) => {
                            let _ = guard.transition(OperationState::Failed);
                            let _ = events.send_control(AppEvent::Error(error));
                            continue;
                        }
                    }
                }
                let session = provider_session
                    .as_ref()
                    .expect("created provider session")
                    .clone();
                let _ = guard.transition(OperationState::Starting);
                let _ = events.send_control(AppEvent::OperationStateChanged {
                    operation_id,
                    state: OperationState::Starting,
                });
                let _ = guard.transition(OperationState::Running);
                let _ = events.send_control(AppEvent::OperationStateChanged {
                    operation_id,
                    state: OperationState::Running,
                });
                let sink = event_sink(
                    events.clone(),
                    guard.clone(),
                    approvals.clone(),
                    interactions.clone(),
                    tool_broker.clone(),
                    store.clone(),
                    SessionTarget {
                        workspace: active_workspace.workspace_id,
                        session: session_id,
                    },
                );
                if let Err(error) = session
                    .start_operation(
                        AgentRequest {
                            session_id,
                            operation_id,
                            model: selected_model.clone(),
                            text,
                            selected_resources: resources,
                        },
                        sink,
                    )
                    .await
                {
                    let _ = guard.transition(OperationState::Failed);
                    let _ = events.send_control(AppEvent::Error(error));
                }
            }
            AppCommand::CancelOperation(operation) => {
                approvals.invalidate_operation(operation);
                interactions.invalidate_operation(operation);
                tool_broker.invalidate_operation(operation);
                if let Some(session) = &provider_session {
                    let _ = cancel_local_first(&guard, session.as_ref(), &events).await;
                }
            }
            AppCommand::ResolveApproval {
                approval_id,
                decision,
            } => {
                if let Some(request) = approvals.pending_request(approval_id) {
                    match approvals.resolve(approval_id, decision.clone(), &request.fingerprint) {
                        Ok(resolved) => {
                            let _ =
                                events.send_control(AppEvent::ApprovalResolved(resolved.clone()));
                            if let Some(active) = &active {
                                let entry = security_activity(
                                    active.session.id,
                                    resolved.operation_id,
                                    format!("Approval resolved: {decision:?}"),
                                );
                                let _ = store
                                    .append_activity(active.workspace_id, active.session.id, &entry)
                                    .await;
                                let _ = events.send_control(AppEvent::Activity(entry));
                            }
                        }
                        Err(_) => emit_plain_error(
                            &events,
                            "That approval is no longer active.",
                            "stale-approval",
                        ),
                    }
                }
            }
            AppCommand::SubmitInteraction {
                interaction_id,
                values,
            } => match interactions.submit(interaction_id, values) {
                Ok(request) => {
                    let _ = events.send_control(AppEvent::InteractionResolved(request));
                }
                Err(message) => emit_plain_error(&events, &message, "interaction-validation"),
            },
            AppCommand::CancelInteraction(id) => {
                if let Ok(request) = interactions.cancel(id) {
                    let _ = events.send_control(AppEvent::InteractionResolved(request));
                }
            }
            AppCommand::ToggleResourcesPanel => {
                settings.resources_visible = !settings.resources_visible;
                let _ = store.save_settings(&settings);
                let _ =
                    events.send_control(AppEvent::ResourcesVisibility(settings.resources_visible));
            }
            AppCommand::ToggleActivityPanel => {
                settings.activity_visible = !settings.activity_visible;
                let _ = store.save_settings(&settings);
                let _ =
                    events.send_control(AppEvent::ActivityVisibility(settings.activity_visible));
            }
            AppCommand::ToggleTheme => {
                settings.theme = match settings.theme {
                    ThemePreference::Dark => ThemePreference::Light,
                    ThemePreference::System | ThemePreference::Light => ThemePreference::Dark,
                };
                let theme = if settings.theme == ThemePreference::Dark {
                    Theme::Dark
                } else {
                    Theme::Light
                };
                let _ = store.save_settings(&settings);
                let _ = events.send_control(AppEvent::ThemeChanged(theme));
            }
            AppCommand::ClearActivity => {
                if let Some(active) = &active
                    && store
                        .clear_activity(active.workspace_id, active.session.id)
                        .is_ok()
                {
                    let _ = events.send_control(AppEvent::ActivityCleared);
                }
            }
            AppCommand::ClearSession(id) => {
                if guard.active().is_some() {
                    emit_plain_error(
                        &events,
                        "Finish or cancel the active request before clearing local history.",
                        "clear-session-active-operation",
                    );
                } else if let Some(active) = &mut active
                    && active.session.id == id
                    && store.clear_session_history(active.workspace_id, id).is_ok()
                {
                    active.session.messages.clear();
                    active.session.artefacts.clear();
                    emit_session_projection(active, &store, &events);
                }
            }
            AppCommand::ShutdownRequested => {
                let mut shutdown = ShutdownSequence::default();
                let _ = shutdown.advance(ShutdownPhase::StopWork);
                if let Some(operation) = guard.active() {
                    if let Some(session) = &provider_session {
                        let _ = cancel_local_first(&guard, session.as_ref(), &events).await;
                    }
                    let _ = shutdown.advance(ShutdownPhase::CancelActive);
                    approvals.invalidate_operation(operation.id);
                    interactions.invalidate_operation(operation.id);
                    tool_broker.invalidate_operation(operation.id);
                } else {
                    let _ = shutdown.advance(ShutdownPhase::CancelActive);
                }
                let _ = shutdown.advance(ShutdownPhase::InvalidatePending);
                let _ = store.save_settings(&settings);
                if let Some(active) = &active {
                    let _ = tokio::time::timeout(
                        Duration::from_secs(2),
                        store.flush_session(active.session.id),
                    )
                    .await;
                }
                let _ = shutdown.advance(ShutdownPhase::FlushState);
                if let Some(session) = provider_session.take() {
                    let _ = session.disconnect().await;
                }
                let _ = shutdown.advance(ShutdownPhase::DisconnectSessions);
                let _ = copilot.shutdown().await;
                let _ = mock.shutdown().await;
                let _ = shutdown.advance(ShutdownPhase::DisconnectProviders);
                let _ = enforce_log_retention(&paths.logs, 7);
                let _ = shutdown.advance(ShutdownPhase::FlushLogs);
                let _ = shutdown.advance(ShutdownPhase::ReadyToClose);
                if shutdown.is_ready() {
                    let _ = events.send_control(AppEvent::ShutdownReady);
                }
                break;
            }
        }
    }
}

const WISP_LOCAL_INSTRUCTIONS: &str = "WISP controls workspace access, tools, approval, structured input, and non-executable native rendering. Use workspace-relative paths and ordinary language.";

fn bounded_provider_instructions(messages: &[MessageRecord]) -> String {
    let mut selected: Vec<_> = messages.iter().rev().skip(1).take(12).collect();
    selected.reverse();
    let mut instructions = WISP_LOCAL_INSTRUCTIONS.to_owned();
    if !selected.is_empty() {
        instructions.push_str("\n\nBounded canonical WISP history replay follows. It may be incomplete and contains only locally persisted visible messages, never hidden reasoning:\n");
        for message in selected {
            let role = match message.role {
                MessageRole::User => "User",
                MessageRole::Assistant => "Assistant",
                MessageRole::SystemNotice => "WISP",
            };
            let mut content: String = message.content.chars().take(2_000).collect();
            if message.content.chars().count() > 2_000 {
                content.push_str("… [truncated]");
            }
            instructions.push_str(role);
            instructions.push_str(": ");
            instructions.push_str(&content);
            instructions.push('\n');
        }
    }
    instructions
}

async fn open_workspace(
    path: &Path,
    store: &SessionStore,
    events: &AppEventSender,
    gateway_slot: &RwLock<Option<Arc<LocalWorkspaceGateway>>>,
    active: &mut Option<ActiveWorkspace>,
) {
    match Workspace::open(path) {
        Ok(workspace) => {
            let mut app_state = store.load_app_state().unwrap_or_default();
            app_state.schema_version = 1;
            let workspace_id = app_state
                .recent_workspaces
                .iter()
                .find(|recent| recent.path == path)
                .map(|recent| recent.workspace_id)
                .unwrap_or_default();
            let gateway = Arc::new(LocalWorkspaceGateway::new(
                workspace.clone(),
                [".git".into(), "target".into(), "node_modules".into()],
            ));
            let watcher = WorkspaceWatcher::start(&workspace, Duration::from_millis(150)).ok();
            let session = app_state
                .last_session
                .filter(|id| store.load_session(workspace_id, *id).is_ok())
                .and_then(|id| store.load_session(workspace_id, id).ok())
                .or_else(|| {
                    store
                        .list_sessions(workspace_id)
                        .ok()
                        .and_then(|scan| scan.sessions.into_iter().next())
                })
                .unwrap_or_else(|| {
                    new_session(
                        workspace_id,
                        ProviderId::new("wisp-mock").expect("static provider"),
                    )
                });
            if !store
                .list_sessions(workspace_id)
                .is_ok_and(|scan| scan.sessions.iter().any(|saved| saved.id == session.id))
                && let Err(error) = store.create_session(&session)
            {
                emit_plain_error(
                    events,
                    "WISP could not create local session history. The workspace was not modified.",
                    &error.to_string(),
                );
                return;
            }
            *gateway_slot.write().await = Some(gateway.clone());
            *active = Some(ActiveWorkspace {
                workspace_id,
                session: session.clone(),
                gateway,
                watcher,
            });
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("Workspace")
                .to_owned();
            app_state.remember_workspace(RecentWorkspace {
                workspace_id,
                path: path.to_path_buf(),
                display_name: name.clone(),
            });
            app_state.last_session = Some(session.id);
            let _ = store.save_app_state(&app_state);
            emit_recent_workspaces(store, events);
            let _ = events.send_control(AppEvent::WorkspaceOpened {
                name,
                path: path.display().to_string(),
            });
            let _ = events.send_control(AppEvent::SessionSelected(session.id));
            if let Some(active) = active.as_ref() {
                emit_resources(active, None, None, events).await;
                emit_session_projection(active, store, events);
            }
        }
        Err(_) => {
            let _ = events.send_control(AppEvent::WorkspaceUnavailable {
                path: path.display().to_string(),
            });
        }
    }
}

fn emit_recent_workspaces(store: &SessionStore, events: &AppEventSender) {
    if let Ok(state) = store.load_app_state() {
        let recent = state
            .recent_workspaces
            .into_iter()
            .map(|workspace| RecentWorkspaceView {
                name: workspace.display_name,
                path: workspace.path.display().to_string(),
            })
            .collect();
        let _ = events.send_control(AppEvent::RecentWorkspacesLoaded(recent));
    }
}

async fn emit_resources(
    active: &ActiveWorkspace,
    directory: Option<ResourcePath>,
    filter: Option<String>,
    events: &AppEventSender,
) {
    let result = if let Some(query) = filter {
        active
            .gateway
            .search(query, 200, CancellationToken::new())
            .await
            .map(|paths| {
                paths
                    .into_iter()
                    .map(|path| ResourceView {
                        name: path
                            .as_path()
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or(path.as_str())
                            .to_owned(),
                        path,
                        is_directory: false,
                        size: None,
                    })
                    .collect()
            })
    } else {
        active
            .gateway
            .list(directory.clone(), None, CancellationToken::new())
            .await
            .map(|entries| {
                entries
                    .into_iter()
                    .map(|entry| ResourceView {
                        path: entry.path,
                        name: entry.name,
                        is_directory: entry.is_directory,
                        size: entry.size,
                    })
                    .collect()
            })
    };
    match result {
        Ok(entries) => {
            let _ = events.send_control(AppEvent::ResourcesLoaded { directory, entries });
        }
        Err(error) => emit_plain_error(
            events,
            "WISP could not refresh the resource list. The workspace remains open.",
            &error.to_string(),
        ),
    }
}

fn emit_session_projection(
    active: &ActiveWorkspace,
    store: &SessionStore,
    events: &AppEventSender,
) {
    if let Ok(scan) = store.list_sessions(active.workspace_id) {
        let sessions = scan
            .sessions
            .into_iter()
            .map(|session| SessionView {
                id: session.id,
                title: session.title,
                provider: session.provider,
                model: session.model,
            })
            .collect();
        let _ = events.send_control(AppEvent::SessionsLoaded(sessions));
    }
    let _ = events.send_control(AppEvent::HistoryLoaded {
        messages: active.session.messages.clone(),
        artefacts: active.session.artefacts.clone(),
    });
    let _ = events.send_control(AppEvent::ActivityCleared);
    if let Ok(activity) = store.load_activity(active.workspace_id, active.session.id) {
        for entry in activity {
            let _ = events.send_control(AppEvent::Activity(entry));
        }
    }
}

fn new_session(workspace_id: WorkspaceId, provider: ProviderId) -> SessionRecord {
    SessionRecord {
        schema_version: 1,
        id: SessionId::new(),
        workspace_id,
        title: "New session".into(),
        provider,
        model: ModelId::new("mock-deterministic").ok(),
        messages: vec![],
        artefacts: vec![],
        updated_at: OffsetDateTime::now_utc(),
    }
}

#[derive(Clone, Copy)]
struct SessionTarget {
    workspace: WorkspaceId,
    session: SessionId,
}

fn event_sink(
    events: AppEventSender,
    guard: Arc<OperationGuard>,
    approvals: Arc<ApprovalBroker>,
    interactions: Arc<InteractionBroker>,
    tools: Arc<ToolBroker>,
    store: SessionStore,
    target: SessionTarget,
) -> AgentEventSink {
    let partial = Arc::new(Mutex::new(String::new()));
    Arc::new(move |event| match event {
        AgentEvent::TextDelta { operation_id, text } => {
            if !operation_is_active(&guard, operation_id) {
                late_event(&events, operation_id);
                return;
            }
            partial
                .lock()
                .expect("partial response poisoned")
                .push_str(&text);
            let _ = events.try_send(AppEvent::TextDelta { operation_id, text });
        }
        AgentEvent::MessageCompleted {
            operation_id,
            content,
        } => {
            if !operation_is_active(&guard, operation_id) {
                late_event(&events, operation_id);
                return;
            }
            *partial.lock().expect("partial response poisoned") = content.clone();
            let _ = events.send_control(AppEvent::AssistantMessageFinal {
                operation_id,
                content: content.clone(),
                incomplete: false,
            });
            let message = MessageRecord {
                schema_version: 1,
                id: MessageId::new(),
                operation_id: Some(operation_id),
                role: MessageRole::Assistant,
                content,
                context: vec![],
                incomplete: false,
                created_at: OffsetDateTime::now_utc(),
            };
            let _ = events.send_control(AppEvent::MessageAdded(message.clone()));
            let store = store.clone();
            tokio::spawn(async move {
                let _ = store
                    .append_message(target.workspace, target.session, &message)
                    .await;
            });
        }
        AgentEvent::ApprovalRequired { mut request, .. } => {
            if !operation_is_active(&guard, request.operation_id) {
                late_event(&events, request.operation_id);
                return;
            }
            request.session_id = target.session;
            let _ = approvals.request(request.clone(), format!("write:{}", request.target));
            let _ = events.send_control(AppEvent::ApprovalPending(request));
        }
        AgentEvent::InteractionRequired { mut request, .. } => {
            if !operation_is_active(&guard, request.operation_id) {
                late_event(&events, request.operation_id);
                return;
            }
            request.session_id = target.session;
            let _ = interactions.request(request.clone());
            let _ = events.send_control(AppEvent::InteractionPending(request));
        }
        AgentEvent::ToolRequested { request, .. } => {
            if !operation_is_active(&guard, request.operation_id) {
                late_event(&events, request.operation_id);
                return;
            }
            let tools = tools.clone();
            let events = events.clone();
            let store = store.clone();
            tokio::spawn(async move {
                let operation_id = request.operation_id;
                let kind = request.kind.clone();
                let result = tools.execute(request).await;
                let entry = ActivityEntry {
                    schema_version: 1,
                    id: ActivityId::new(),
                    timestamp: OffsetDateTime::now_utc(),
                    severity: if result.success {
                        ActivitySeverity::Information
                    } else {
                        ActivitySeverity::Warning
                    },
                    category: ActivityCategory::Tool,
                    session_id: Some(target.session),
                    operation_id: Some(operation_id),
                    provider: None,
                    summary: result.safe_message,
                    details: Some(serde_json::json!({"tool":format!("{kind:?}")})),
                    security_relevant: matches!(
                        kind,
                        ToolKind::ReadResource | ToolKind::ApplyApprovedWrite
                    ),
                };
                let _ = store
                    .append_activity(target.workspace, target.session, &entry)
                    .await;
                let _ = events.send_control(AppEvent::Activity(entry));
            });
        }
        AgentEvent::ActivityReported { entry, .. } => {
            let _ = events.send_control(AppEvent::Activity(entry.clone()));
            let store = store.clone();
            tokio::spawn(async move {
                let _ = store
                    .append_activity(target.workspace, target.session, &entry)
                    .await;
            });
        }
        AgentEvent::Completed { operation_id } => match guard.transition(OperationState::Completed)
        {
            Ok(operation) => {
                let _ = events.send_control(AppEvent::OperationStateChanged {
                    operation_id,
                    state: operation.state,
                });
            }
            Err(_) => late_event(&events, operation_id),
        },
        AgentEvent::Cancelled { operation_id } => {
            let Ok(operation) = guard.transition(OperationState::Cancelled) else {
                late_event(&events, operation_id);
                return;
            };
            let _ = events.send_control(AppEvent::OperationStateChanged {
                operation_id,
                state: operation.state,
            });
            let content = partial.lock().expect("partial response poisoned").clone();
            if !content.is_empty() {
                let message = MessageRecord {
                    schema_version: 1,
                    id: MessageId::new(),
                    operation_id: Some(operation_id),
                    role: MessageRole::Assistant,
                    content,
                    context: vec![],
                    incomplete: true,
                    created_at: OffsetDateTime::now_utc(),
                };
                let _ = events.send_control(AppEvent::AssistantMessageFinal {
                    operation_id,
                    content: message.content.clone(),
                    incomplete: true,
                });
                let _ = events.send_control(AppEvent::MessageAdded(message.clone()));
                let store = store.clone();
                tokio::spawn(async move {
                    let _ = store
                        .append_message(target.workspace, target.session, &message)
                        .await;
                });
            }
        }
        AgentEvent::Failed {
            operation_id,
            error,
        } => {
            if let Ok(operation) = guard.transition(OperationState::Failed) {
                let _ = events.send_control(AppEvent::OperationStateChanged {
                    operation_id,
                    state: operation.state,
                });
            }
            let _ = events.send_control(AppEvent::Error(error));
        }
        AgentEvent::ArtefactProduced { artefact, .. }
        | AgentEvent::ArtefactUpdated { artefact, .. } => {
            if !operation_is_active(&guard, artefact.operation_id) {
                late_event(&events, artefact.operation_id);
                return;
            }
            if artefact.validate().is_ok() {
                let _ = store.save_artefact(target.workspace, target.session, &artefact);
                let _ = events.send_control(AppEvent::ArtefactUpserted(artefact));
            } else {
                let _ = events.send_control(AppEvent::Error(WispError::safe(
                    WispErrorKind::InvalidProviderEvent,
                    "The provider returned unsupported structured content. WISP kept the rest of the session usable.",
                    "invalid-artefact",
                )));
            }
        }
        AgentEvent::UsageReported {
            operation_id,
            usage,
        } => {
            let entry = ActivityEntry {
                schema_version: 1,
                id: ActivityId::new(),
                timestamp: OffsetDateTime::now_utc(),
                severity: ActivitySeverity::Information,
                category: ActivityCategory::Provider,
                session_id: Some(target.session),
                operation_id: Some(operation_id),
                provider: None,
                summary: "The provider reported usage for this request.".into(),
                details: Some(serde_json::json!({
                    "input_tokens": usage.input_tokens,
                    "output_tokens": usage.output_tokens,
                    "provider_reported": usage.provider_reported,
                })),
                security_relevant: false,
            };
            let _ = events.send_control(AppEvent::Activity(entry.clone()));
            let store = store.clone();
            tokio::spawn(async move {
                let _ = store
                    .append_activity(target.workspace, target.session, &entry)
                    .await;
            });
        }
        AgentEvent::StatusChanged { .. } => {}
    })
}

fn operation_is_active(guard: &OperationGuard, operation: OperationId) -> bool {
    guard
        .active()
        .is_some_and(|active| active.id == operation && !active.state.is_terminal())
}

fn late_event(events: &AppEventSender, operation: OperationId) {
    let _ = events.send_control(AppEvent::Activity(ActivityEntry {
        schema_version: 1,
        id: ActivityId::new(),
        timestamp: OffsetDateTime::now_utc(),
        severity: ActivitySeverity::Warning,
        category: ActivityCategory::Diagnostic,
        session_id: None,
        operation_id: Some(operation),
        provider: None,
        summary: "A late provider event was ignored after the request ended.".into(),
        details: None,
        security_relevant: false,
    }));
}
fn security_activity(session: SessionId, operation: OperationId, summary: String) -> ActivityEntry {
    ActivityEntry {
        schema_version: 1,
        id: ActivityId::new(),
        timestamp: OffsetDateTime::now_utc(),
        severity: ActivitySeverity::Information,
        category: ActivityCategory::Approval,
        session_id: Some(session),
        operation_id: Some(operation),
        provider: None,
        summary,
        details: None,
        security_relevant: true,
    }
}
fn emit_plain_error(events: &AppEventSender, summary: &str, code: &str) {
    let _ = events.send_control(AppEvent::Error(WispError::safe(
        WispErrorKind::Internal,
        summary,
        code,
    )));
}

struct WorkspaceTools(Arc<RwLock<Option<Arc<LocalWorkspaceGateway>>>>);
#[async_trait]
impl ToolExecutor for WorkspaceTools {
    async fn list(&self, path: Option<ResourcePath>) -> Result<serde_json::Value, WispError> {
        let gateway = self.gateway().await?;
        let entries = gateway
            .list(path, None, CancellationToken::new())
            .await
            .map_err(workspace_error)?;
        Ok(serde_json::json!(entries.into_iter().map(|entry| serde_json::json!({"path":entry.path,"directory":entry.is_directory,"size":entry.size})).collect::<Vec<_>>()))
    }
    async fn read_text(&self, path: ResourcePath) -> Result<String, WispError> {
        self.gateway()
            .await?
            .read_text(path, DEFAULT_READ_LIMIT, CancellationToken::new())
            .await
            .map_err(workspace_error)
    }
    async fn search(&self, query: String) -> Result<Vec<ResourcePath>, WispError> {
        self.gateway()
            .await?
            .search(query, 200, CancellationToken::new())
            .await
            .map_err(workspace_error)
    }
    async fn apply_write(&self, proposal: WriteProposal) -> Result<(), WispError> {
        self.gateway()
            .await?
            .apply_write(proposal, CancellationToken::new())
            .await
            .map_err(workspace_error)
    }
}

struct DesktopCopilotHost {
    gateway: Arc<RwLock<Option<Arc<LocalWorkspaceGateway>>>>,
    tools: Arc<ToolBroker>,
    approvals: Arc<ApprovalBroker>,
    interactions: Arc<InteractionBroker>,
    events: AppEventSender,
    store: SessionStore,
    session_workspaces: Mutex<HashMap<SessionId, WorkspaceId>>,
}

impl DesktopCopilotHost {
    fn register_session(&self, workspace: WorkspaceId, session: SessionId) {
        self.session_workspaces
            .lock()
            .expect("session workspace map poisoned")
            .insert(session, workspace);
    }

    async fn record_activity(&self, session: SessionId, entry: &ActivityEntry) {
        let workspace = self
            .session_workspaces
            .lock()
            .expect("session workspace map poisoned")
            .get(&session)
            .copied();
        if let Some(workspace) = workspace {
            let _ = self.store.append_activity(workspace, session, entry).await;
        }
        let _ = self.events.send_control(AppEvent::Activity(entry.clone()));
    }
    async fn gateway(&self) -> Result<Arc<LocalWorkspaceGateway>, WispError> {
        self.gateway.read().await.clone().ok_or_else(|| {
            WispError::safe(
                WispErrorKind::Workspace,
                "Choose a workspace before allowing provider resource access.",
                "workspace-required-for-provider",
            )
        })
    }

    async fn approval(
        &self,
        session: SessionId,
        operation: OperationId,
        call: ToolCallId,
        target: ResourcePath,
        reason: Option<String>,
        argument_digest: String,
    ) -> ApprovalDecision {
        let policy_key = format!("write:{target}");
        if self.approvals.has_session_grant(&policy_key) {
            return ApprovalDecision::AllowForSession;
        }
        let fingerprint =
            ApprovalRequest::fingerprint(operation, call, &target, &argument_digest, 1);
        let request = ApprovalRequest {
            schema_version: 1,
            id: ApprovalId::new(),
            session_id: session,
            operation_id: operation,
            tool_call_id: call,
            provider: ProviderId::new("github-copilot").expect("static provider"),
            action: "Apply an exact proposed workspace file change".into(),
            target,
            reason,
            argument_digest,
            policy_version: 1,
            fingerprint,
            status: ApprovalStatus::Pending,
        };
        let Ok(response) = self.approvals.request(request.clone(), policy_key) else {
            return ApprovalDecision::Reject;
        };
        let _ = self.events.send_control(AppEvent::ApprovalPending(request));
        response.await.unwrap_or(ApprovalDecision::Reject)
    }
}

#[async_trait]
impl CopilotHost for DesktopCopilotHost {
    async fn read_workspace_text(
        &self,
        session: SessionId,
        operation: OperationId,
        path: ResourcePath,
    ) -> Result<String, WispError> {
        let content = self
            .gateway()
            .await?
            .read_text(path.clone(), DEFAULT_READ_LIMIT, CancellationToken::new())
            .await
            .map_err(workspace_error)?;
        let entry = ActivityEntry {
            schema_version: 1,
            id: ActivityId::new(),
            timestamp: OffsetDateTime::now_utc(),
            severity: ActivitySeverity::Information,
            category: ActivityCategory::Workspace,
            session_id: Some(session),
            operation_id: Some(operation),
            provider: ProviderId::new("github-copilot").ok(),
            summary: format!("GitHub Copilot read text from {path} through WISP."),
            details: Some(serde_json::json!({
                "access":"local read",
                "disclosure":"tool result returned to selected remote provider"
            })),
            security_relevant: true,
        };
        self.record_activity(session, &entry).await;
        Ok(content)
    }

    async fn list_workspace(
        &self,
        path: Option<ResourcePath>,
    ) -> Result<Vec<HostFsEntry>, WispError> {
        self.gateway()
            .await?
            .list(path, None, CancellationToken::new())
            .await
            .map(|entries| {
                entries
                    .into_iter()
                    .map(|entry| HostFsEntry {
                        name: entry.name,
                        is_directory: entry.is_directory,
                        size: entry.size,
                    })
                    .collect()
            })
            .map_err(workspace_error)
    }

    async fn workspace_exists(&self, path: ResourcePath) -> Result<bool, WispError> {
        Ok(self
            .gateway()
            .await?
            .workspace()
            .resolve_existing(&path)
            .is_ok())
    }

    async fn apply_workspace_write(
        &self,
        session: SessionId,
        operation: OperationId,
        path: ResourcePath,
        content: String,
    ) -> Result<(), WispError> {
        if content.len() > DEFAULT_READ_LIMIT as usize {
            return Err(WispError::safe(
                WispErrorKind::ToolValidation,
                "The proposed file content exceeds the WISP R1 limit.",
                "write-content-too-large",
            ));
        }
        let gateway = self.gateway().await?;
        let base_digest = match gateway
            .read_text(path.clone(), DEFAULT_READ_LIMIT, CancellationToken::new())
            .await
        {
            Ok(existing) => Some(format!("{:x}", Sha256::digest(existing.as_bytes()))),
            Err(WorkspaceError::Missing) => None,
            Err(error) => return Err(workspace_error(error)),
        };
        let content_digest = format!("{:x}", Sha256::digest(content.as_bytes()));
        let proposal = WriteProposal {
            target: path.clone(),
            content,
            content_digest: content_digest.clone(),
            base_digest,
            policy_version: 1,
        };
        let argument_digest = proposal.approval_argument_digest();
        let decision = self
            .approval(
                session,
                operation,
                ToolCallId::new(),
                path,
                Some("GitHub Copilot requested this exact file content through WISP.".into()),
                argument_digest,
            )
            .await;
        if decision == ApprovalDecision::Reject {
            return Err(WispError::safe(
                WispErrorKind::ToolDenied,
                "The proposed workspace change was not approved.",
                "write-rejected",
            ));
        }
        gateway
            .apply_write(proposal, CancellationToken::new())
            .await
            .map_err(workspace_error)?;
        let entry = ActivityEntry {
            schema_version: 1,
            id: ActivityId::new(),
            timestamp: OffsetDateTime::now_utc(),
            severity: ActivitySeverity::Information,
            category: ActivityCategory::Tool,
            session_id: Some(session),
            operation_id: Some(operation),
            provider: ProviderId::new("github-copilot").ok(),
            summary: "WISP applied the exact approved workspace write atomically.".into(),
            details: None,
            security_relevant: true,
        };
        self.record_activity(session, &entry).await;
        Ok(())
    }

    async fn execute_tool(
        &self,
        session: SessionId,
        operation: OperationId,
        call: ToolCallId,
        kind: ToolKind,
        arguments: serde_json::Value,
    ) -> wisp_domain::ToolResult {
        if kind == ToolKind::ApplyApprovedWrite {
            let proposal = arguments.get("proposal").cloned().unwrap_or_default();
            let decoded: Result<WriteProposal, _> = serde_json::from_value(proposal);
            return match decoded {
                Ok(proposal) => match self
                    .apply_workspace_write(session, operation, proposal.target, proposal.content)
                    .await
                {
                    Ok(()) => wisp_domain::ToolResult {
                        success: true,
                        value: serde_json::json!({"applied":true}),
                        safe_message: "The exact approved write was applied.".into(),
                    },
                    Err(error) => wisp_domain::ToolResult {
                        success: false,
                        value: serde_json::json!({"error_kind":error.kind.to_string()}),
                        safe_message: error.summary,
                    },
                },
                Err(_) => wisp_domain::ToolResult {
                    success: false,
                    value: serde_json::json!({"error":"invalid proposal"}),
                    safe_message: "The provider supplied an invalid write proposal.".into(),
                },
            };
        }
        let result = self
            .tools
            .execute(ToolRequest {
                schema_version: 1,
                id: call,
                operation_id: operation,
                kind: kind.clone(),
                arguments,
            })
            .await;
        let entry = ActivityEntry {
            schema_version: 1,
            id: ActivityId::new(),
            timestamp: OffsetDateTime::now_utc(),
            severity: if result.success {
                ActivitySeverity::Information
            } else {
                ActivitySeverity::Warning
            },
            category: ActivityCategory::Tool,
            session_id: Some(session),
            operation_id: Some(operation),
            provider: ProviderId::new("github-copilot").ok(),
            summary: result.safe_message.clone(),
            details: Some(serde_json::json!({"tool": format!("{kind:?}")})),
            security_relevant: matches!(
                kind,
                ToolKind::ReadResource | ToolKind::ApplyApprovedWrite
            ),
        };
        self.record_activity(session, &entry).await;
        result
    }

    async fn request_permission(
        &self,
        session: SessionId,
        operation: OperationId,
        call: ToolCallId,
        data: serde_json::Value,
    ) -> ApprovalDecision {
        let target = find_resource_path(&data).unwrap_or_else(|| {
            ResourcePath::parse("provider-action").expect("static resource path")
        });
        let digest = format!("{:x}", Sha256::digest(data.to_string().as_bytes()));
        self.approval(
            session,
            operation,
            call,
            target,
            Some("GitHub Copilot requested a consequential local action.".into()),
            digest,
        )
        .await
    }

    async fn request_form(
        &self,
        session: SessionId,
        operation: OperationId,
        message: String,
        schema: serde_json::Value,
    ) -> Option<serde_json::Value> {
        let fields = form_fields(&schema)?;
        let request = InteractionRequest {
            schema_version: 1,
            id: InteractionId::new(),
            session_id: session,
            operation_id: operation,
            kind: InteractionKind::Form { fields },
            pending: true,
        };
        let response = self.interactions.request(request.clone()).ok()?;
        let _ = self
            .events
            .send_control(AppEvent::InteractionPending(request));
        let _ = message;
        match response.await.ok()? {
            InteractionOutcome::Submitted(values) => Some(values),
            InteractionOutcome::Cancelled | InteractionOutcome::Unsupported => None,
        }
    }

    async fn request_question(
        &self,
        session: SessionId,
        operation: OperationId,
        question: String,
        choices: Vec<String>,
        allow_freeform: bool,
    ) -> Option<String> {
        if choices.is_empty() && !allow_freeform {
            return None;
        }
        let request = InteractionRequest {
            schema_version: 1,
            id: InteractionId::new(),
            session_id: session,
            operation_id: operation,
            kind: InteractionKind::Question {
                prompt: question,
                choices,
            },
            pending: true,
        };
        let response = self.interactions.request(request.clone()).ok()?;
        let _ = self
            .events
            .send_control(AppEvent::InteractionPending(request));
        match response.await.ok()? {
            InteractionOutcome::Submitted(value) => value.as_str().map(ToOwned::to_owned),
            InteractionOutcome::Cancelled | InteractionOutcome::Unsupported => None,
        }
    }
}

fn find_resource_path(value: &serde_json::Value) -> Option<ResourcePath> {
    match value {
        serde_json::Value::Object(object) => {
            for key in ["path", "target", "filePath", "file_path"] {
                if let Some(path) = object.get(key).and_then(serde_json::Value::as_str)
                    && let Ok(path) = ResourcePath::parse(path.trim_start_matches("/workspace/"))
                {
                    return Some(path);
                }
            }
            object.values().find_map(find_resource_path)
        }
        serde_json::Value::Array(values) => values.iter().find_map(find_resource_path),
        _ => None,
    }
}

fn form_fields(schema: &serde_json::Value) -> Option<Vec<FormField>> {
    let object = schema.as_object()?;
    if object.get("type").and_then(serde_json::Value::as_str) != Some("object") {
        return None;
    }
    let properties = object.get("properties")?.as_object()?;
    let required = object
        .get("required")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    properties
        .iter()
        .map(|(key, schema)| {
            let field = schema.as_object()?;
            let kind =
                if let Some(choices) = field.get("enum").and_then(serde_json::Value::as_array) {
                    let choices: Option<Vec<_>> = choices
                        .iter()
                        .map(|choice| choice.as_str().map(ToOwned::to_owned))
                        .collect();
                    FieldKind::SingleChoice(choices?)
                } else {
                    match field.get("type").and_then(serde_json::Value::as_str)? {
                        "string" => FieldKind::ShortText,
                        "boolean" => FieldKind::Boolean,
                        "integer" => FieldKind::Integer,
                        "number" => FieldKind::Number,
                        _ => return None,
                    }
                };
            Some(FormField {
                key: key.clone(),
                label: field
                    .get("title")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or(key)
                    .to_owned(),
                required: required
                    .iter()
                    .any(|required| required.as_str() == Some(key)),
                kind,
            })
        })
        .collect()
}
impl WorkspaceTools {
    async fn gateway(&self) -> Result<Arc<LocalWorkspaceGateway>, WispError> {
        self.0.read().await.clone().ok_or_else(|| {
            WispError::safe(
                WispErrorKind::Workspace,
                "No workspace is active.",
                "workspace-required",
            )
        })
    }
}
fn workspace_error(_: WorkspaceError) -> WispError {
    WispError::safe(
        WispErrorKind::Workspace,
        "The workspace action could not be completed safely.",
        "workspace-action-failed",
    )
}

fn initialize_logging(paths: &AppPaths) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let _ = std::fs::create_dir_all(&paths.logs);
    let appender = tracing_appender::rolling::daily(&paths.logs, "wisp.jsonl");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_writer(writer)
        .with_target(false)
        .finish();
    let _ = tracing::subscriber::set_global_default(subscriber);
    Some(guard)
}
