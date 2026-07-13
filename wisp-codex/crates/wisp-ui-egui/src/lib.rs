//! Native egui rendering for WISP-owned view models.

use crossbeam_channel::Receiver;
use egui::{Color32, RichText};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use serde_json::{Map, Value};
use similar::{ChangeTag, TextDiff};
use std::{collections::HashMap, io::Cursor};
use wisp_application::{
    AppCommand, AppEvent, ResourcePreviewView, Theme, UiCommandSender, UiViewState,
};
use wisp_domain::{
    ApprovalDecision, FieldKind, InteractionId, InteractionKind, InteractionRequest, MessageRole,
    NotificationLevel, UiArtefact, UiArtefactKind,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LayoutMode {
    pub show_resources: bool,
    pub show_activity: bool,
}
impl LayoutMode {
    pub fn for_width(width: f32, requested_resources: bool, requested_activity: bool) -> Self {
        if width < 700.0 {
            Self {
                show_resources: false,
                show_activity: false,
            }
        } else if width < 1_000.0 {
            Self {
                show_resources: requested_resources,
                show_activity: false,
            }
        } else {
            Self {
                show_resources: requested_resources,
                show_activity: requested_activity,
            }
        }
    }
}

pub struct WispApp {
    commands: UiCommandSender,
    events: Receiver<AppEvent>,
    pub view: UiViewState,
    composer: String,
    form_values: HashMap<InteractionId, Map<String, Value>>,
    show_settings: bool,
    show_sessions: bool,
    resource_filter: String,
    rename_title: String,
    pending_delete: Option<wisp_domain::SessionId>,
    shutdown_requested: bool,
}

impl WispApp {
    pub fn new(commands: UiCommandSender, events: Receiver<AppEvent>) -> Self {
        Self {
            commands,
            events,
            view: UiViewState::default(),
            composer: String::new(),
            form_values: HashMap::new(),
            show_settings: false,
            show_sessions: false,
            resource_filter: String::new(),
            rename_title: String::new(),
            pending_delete: None,
            shutdown_requested: false,
        }
    }

    fn drain_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            self.view.reduce(event);
        }
    }
    fn emit(&self, command: AppCommand) {
        let _ = self.commands.try_send(command);
    }

    fn header(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("wisp-header").show(root, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("WISP");
                let workspace = self
                    .view
                    .workspace
                    .as_ref()
                    .map(|(name, _)| name.as_str())
                    .unwrap_or("No workspace");
                ui.label(workspace).on_hover_text(
                    self.view
                        .workspace
                        .as_ref()
                        .map(|(_, path)| path)
                        .cloned()
                        .unwrap_or_default(),
                );
                ui.separator();
                let session_label = self
                    .view
                    .active_session
                    .and_then(|id| {
                        self.view
                            .sessions
                            .iter()
                            .find(|session| session.id == id)
                            .map(|session| session.title.clone())
                    })
                    .unwrap_or_else(|| "No session".into());
                egui::ComboBox::from_id_salt("session-picker")
                    .selected_text(session_label)
                    .show_ui(ui, |ui| {
                        for session in self.view.sessions.clone() {
                            if ui
                                .selectable_label(
                                    self.view.active_session == Some(session.id),
                                    &session.title,
                                )
                                .clicked()
                            {
                                self.emit(AppCommand::SelectSession(session.id));
                            }
                        }
                    });
                if ui.button("New session").clicked() {
                    self.emit(AppCommand::CreateSession);
                }
                if ui.button("Manage sessions").clicked() {
                    self.show_sessions = true;
                }
                ui.separator();
                let provider_label = self
                    .view
                    .provider
                    .as_ref()
                    .and_then(|id| {
                        self.view
                            .providers
                            .iter()
                            .find(|provider| &provider.identity.id == id)
                            .map(|provider| provider.identity.display_name.clone())
                    })
                    .unwrap_or_else(|| "Choose provider".into());
                egui::ComboBox::from_id_salt("provider-picker")
                    .selected_text(provider_label)
                    .show_ui(ui, |ui| {
                        for provider in self.view.providers.clone() {
                            if ui
                                .selectable_label(
                                    self.view.provider.as_ref() == Some(&provider.identity.id),
                                    &provider.identity.display_name,
                                )
                                .clicked()
                            {
                                self.emit(AppCommand::SelectProvider(provider.identity.id));
                            }
                        }
                    });
                let models = self
                    .view
                    .providers
                    .iter()
                    .find(|provider| Some(&provider.identity.id) == self.view.provider.as_ref())
                    .map(|provider| provider.models.clone())
                    .unwrap_or_default();
                egui::ComboBox::from_id_salt("model-picker")
                    .selected_text(
                        self.view
                            .model
                            .as_ref()
                            .map(ToString::to_string)
                            .unwrap_or_else(|| "Choose model".into()),
                    )
                    .show_ui(ui, |ui| {
                        for model in models {
                            if ui
                                .selectable_label(
                                    self.view.model.as_ref() == Some(&model.id),
                                    &model.display_name,
                                )
                                .clicked()
                            {
                                self.emit(AppCommand::SelectModel(model.id));
                            }
                        }
                    });
                ui.label(format!("Status: {:?}", self.view.provider_status));
                if ui
                    .button("Workspace…")
                    .on_hover_text("Choose a local workspace")
                    .clicked()
                {
                    self.emit(AppCommand::OpenWorkspace);
                }
                egui::ComboBox::from_id_salt("recent-workspaces")
                    .selected_text("Recent")
                    .show_ui(ui, |ui| {
                        for workspace in self.view.recent_workspaces.clone() {
                            if ui.button(&workspace.name).clicked() {
                                self.emit(AppCommand::OpenWorkspacePath(workspace.path));
                            }
                        }
                    });
                if ui
                    .add_enabled(self.view.workspace.is_some(), egui::Button::new("Close"))
                    .clicked()
                {
                    self.emit(AppCommand::CloseWorkspace);
                }
                if ui
                    .selectable_label(self.view.resources_visible, "Resources")
                    .clicked()
                {
                    self.emit(AppCommand::ToggleResourcesPanel);
                    self.view.resources_visible = !self.view.resources_visible;
                }
                if ui
                    .selectable_label(self.view.activity_visible, "Activity")
                    .clicked()
                {
                    self.emit(AppCommand::ToggleActivityPanel);
                    self.view.activity_visible = !self.view.activity_visible;
                }
                if ui.button("Settings").clicked() {
                    self.show_settings = true;
                }
                let theme_label = if self.view.theme == Theme::Dark {
                    "Use light appearance"
                } else {
                    "Use dark appearance"
                };
                if ui.button(theme_label).clicked() {
                    self.emit(AppCommand::ToggleTheme);
                    self.view.theme = if self.view.theme == Theme::Dark {
                        Theme::Light
                    } else {
                        Theme::Dark
                    };
                    apply_theme(ui.ctx(), self.view.theme);
                }
            });
        });
    }

    fn resources(&mut self, root: &mut egui::Ui) {
        egui::Panel::left("resources")
            .default_size(240.0)
            .resizable(true)
            .show(root, |ui| {
                ui.heading("Resources");
                ui.horizontal(|ui| {
                    if ui.button("Root").clicked() {
                        self.emit(AppCommand::ExpandResource(None));
                    }
                    if ui.button("Up").clicked() {
                        let parent = self.view.resource_directory.as_ref().and_then(|path| {
                            path.as_path().parent().and_then(|parent| {
                                (!parent.as_os_str().is_empty()).then(|| {
                                    wisp_domain::ResourcePath::parse(
                                        parent.to_string_lossy().replace('\\', "/"),
                                    )
                                    .ok()
                                })
                            })
                        });
                        self.emit(AppCommand::ExpandResource(parent.flatten()));
                    }
                    if ui.button("Refresh").clicked() {
                        self.emit(AppCommand::RefreshWorkspace);
                    }
                });
                let filter = ui.add(
                    egui::TextEdit::singleline(&mut self.resource_filter)
                        .hint_text("Filter names and paths"),
                );
                if filter.changed() {
                    self.emit(AppCommand::FilterResources(self.resource_filter.clone()));
                }
                if let Some(directory) = &self.view.resource_directory {
                    ui.small(format!("Folder: {directory}"));
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        for entry in self.view.resources.clone() {
                            ui.horizontal(|ui| {
                                if entry.is_directory {
                                    if ui.button(format!("▸ {}", entry.name)).clicked() {
                                        self.emit(AppCommand::ExpandResource(Some(
                                            entry.path.clone(),
                                        )));
                                    }
                                } else {
                                    if ui.button(format!("• {}", entry.name)).clicked() {
                                        self.emit(AppCommand::PreviewResource(entry.path.clone()));
                                    }
                                }
                                if ui.small_button("Add context").clicked() {
                                    self.emit(AppCommand::SelectResource(entry.path));
                                }
                            });
                        }
                    });
                if let Some(preview) = &self.view.resource_preview {
                    ui.separator();
                    ui.strong("Safe preview");
                    match preview {
                        ResourcePreviewView::Text {
                            path,
                            media_type,
                            size,
                            content,
                        } => {
                            ui.small(format!("{path} · {media_type} · {size} bytes"));
                            egui::ScrollArea::both().max_height(240.0).show(ui, |ui| {
                                if media_type == "text/markdown" {
                                    render_markdown(ui, content);
                                } else {
                                    ui.monospace(content);
                                }
                            });
                        }
                        ResourcePreviewView::Raster {
                            path,
                            media_type,
                            size,
                            bytes,
                        } => {
                            ui.small(format!("{path} · {media_type} · {size} bytes"));
                            if let Ok(image) = decode_raster(bytes) {
                                let texture = ui.ctx().load_texture(
                                    format!("wisp-preview-{path}"),
                                    image,
                                    egui::TextureOptions::LINEAR,
                                );
                                ui.add(
                                    egui::Image::new((texture.id(), texture.size_vec2()))
                                        .max_width(220.0),
                                );
                            } else {
                                ui.label("The raster preview is invalid or exceeds safe limits.");
                            }
                        }
                        ResourcePreviewView::MetadataOnly {
                            path,
                            size,
                            reason,
                            provider_processing_available,
                        } => {
                            ui.label(format!("{path} · {size} bytes"));
                            ui.label(reason);
                            ui.small(if *provider_processing_available {
                                "This type may be disclosed to the selected provider only through an explicit supported action."
                            } else {
                                "Provider processing is unavailable for this type."
                            });
                        }
                    }
                }
                ui.separator();
                ui.strong("Request context");
                for path in &self.view.selected_resources {
                    ui.horizontal(|ui| {
                        ui.label(path.as_str());
                        if ui.button("Remove").clicked() {
                            self.emit(AppCommand::RemoveContextResource(path.clone()));
                        }
                    });
                }
            });
    }

    fn activity(&mut self, root: &mut egui::Ui) {
        egui::Panel::right("activity")
            .default_size(280.0)
            .resizable(true)
            .show(root, |ui| {
                ui.heading("Activity");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for entry in &self.view.activity {
                        ui.group(|ui| {
                            ui.label(RichText::new(&entry.summary).strong());
                            ui.small(format!("{:?} · {:?}", entry.category, entry.severity));
                            if let Some(details) = &entry.details {
                                ui.collapsing("Details", |ui| {
                                    ui.monospace(details.to_string());
                                });
                            }
                        });
                    }
                });
            });
    }

    fn central(&mut self, root: &mut egui::Ui) {
        egui::CentralPanel::default().show(root, |ui| {
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if self.view.messages.is_empty()
                        && self.view.streamed_text.is_empty()
                        && self.view.pending_approvals.is_empty()
                        && self.view.pending_interactions.is_empty()
                    {
                        ui.vertical_centered(|ui| {
                            ui.heading("Work with your workspace");
                            ui.label("Ask a question, select relevant files, or use the mock provider without a network connection.");
                        });
                    }
                    for message in &self.view.messages {
                        ui.group(|ui| {
                            let role = match message.role {
                                MessageRole::User => "You",
                                MessageRole::Assistant => "Assistant",
                                MessageRole::SystemNotice => "WISP",
                            };
                            let state = if message.incomplete { " · incomplete" } else { "" };
                            ui.small(format!("{role}{state}"));
                            render_markdown(ui, &message.content);
                            if !message.context.is_empty() {
                                ui.collapsing("Exact request context", |ui| {
                                    for context in &message.context {
                                        let availability = if context.available {
                                            "available at submission"
                                        } else {
                                            "missing at submission"
                                        };
                                        ui.small(format!(
                                            "{} · {availability} · {:?}",
                                            context.path, context.disclosure
                                        ));
                                    }
                                });
                            }
                        });
                    }
                    for (operation, text) in &self.view.streamed_text {
                        ui.group(|ui| {
                            ui.small(format!("Assistant · streaming · {operation}"));
                            render_markdown(ui, text);
                        });
                    }
                    for artefact in &self.view.artefacts {
                        ui.group(|ui| render_artefact(ui, artefact));
                    }
                    for request in self.view.pending_approvals.clone() {
                        self.approval(ui, &request);
                    }
                    for request in self.view.pending_interactions.clone() {
                        self.interaction(ui, &request);
                    }
                    for error in &self.view.errors {
                        ui.group(|ui| {
                            ui.label(
                                RichText::new(&error.summary)
                                    .color(ui.visuals().error_fg_color)
                                    .strong(),
                            );
                            if let Some(action) = &error.next_action {
                                ui.label(action);
                            }
                            ui.collapsing("Technical details", |ui| {
                                ui.monospace(&error.diagnostic_code);
                            });
                        });
                    }
                });
        });
    }

    fn composer_panel(&mut self, root: &mut egui::Ui) {
        egui::Panel::bottom("composer")
            .resizable(false)
            .exact_size(150.0)
            .show(root, |ui| self.composer(ui));
    }

    fn composer(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for path in &self.view.selected_resources {
                ui.label(
                    RichText::new(path.as_str()).background_color(ui.visuals().faint_bg_color),
                );
            }
        });
        let edit = egui::TextEdit::multiline(&mut self.composer)
            .hint_text("Ask about your workspace…")
            .desired_rows(3)
            .lock_focus(true);
        let response = ui.add_sized([ui.available_width(), 72.0], edit);
        let shortcut =
            ui.input(|input| input.modifiers.command && input.key_pressed(egui::Key::Enter));
        ui.horizontal(|ui| {
            let can_send = !self.composer.trim().is_empty()
                && self.view.active_session.is_some()
                && self.view.active_operation.is_none();
            if ui
                .add_enabled(can_send, egui::Button::new("Send"))
                .clicked()
                || (shortcut && can_send && response.has_focus())
            {
                let text = std::mem::take(&mut self.composer);
                self.emit(AppCommand::SendMessage {
                    session_id: self.view.active_session.expect("checked"),
                    text,
                    resources: self.view.selected_resources.clone(),
                });
            }
            if let Some((operation, _)) = self.view.active_operation
                && ui.button("Cancel request").clicked()
            {
                self.emit(AppCommand::CancelOperation(operation));
            }
            ui.label(
                self.view
                    .provider
                    .as_ref()
                    .map(|provider| format!("Provider: {provider}"))
                    .unwrap_or_else(|| "Choose a provider".into()),
            );
        });
    }

    fn approval(&mut self, ui: &mut egui::Ui, request: &wisp_domain::ApprovalRequest) {
        ui.group(|ui| {
            ui.label(RichText::new("Approval needed").strong());
            ui.label(&request.action);
            ui.label(format!("Target: {}", request.target));
            ui.label(format!("Provider: {}", request.provider));
            if let Some(reason) = &request.reason {
                ui.label(format!("Reason: {reason}"));
            }
            ui.horizontal(|ui| {
                if ui.button("Reject").clicked() {
                    self.emit(AppCommand::ResolveApproval {
                        approval_id: request.id,
                        decision: ApprovalDecision::Reject,
                    });
                }
                if ui.button("Allow once").clicked() {
                    self.emit(AppCommand::ResolveApproval {
                        approval_id: request.id,
                        decision: ApprovalDecision::AllowOnce,
                    });
                }
                if ui
                    .button("Allow matching action for this session")
                    .clicked()
                {
                    self.emit(AppCommand::ResolveApproval {
                        approval_id: request.id,
                        decision: ApprovalDecision::AllowForSession,
                    });
                }
            });
        });
    }

    fn interaction(&mut self, ui: &mut egui::Ui, request: &InteractionRequest) {
        ui.group(|ui| {
            ui.label(RichText::new("Your input is needed").strong());
            let values = self.form_values.entry(request.id).or_default();
            match &request.kind {
                InteractionKind::Question { prompt, choices } => {
                    ui.label(prompt);
                    let current = values
                        .entry("answer")
                        .or_insert(Value::String(String::new()));
                    let answer = current.as_str().unwrap_or_default().to_owned();
                    let mut selected = answer;
                    if choices.is_empty() {
                        ui.text_edit_singleline(&mut selected);
                    } else {
                        egui::ComboBox::from_id_salt(request.id)
                            .selected_text(if selected.is_empty() {
                                "Choose…"
                            } else {
                                &selected
                            })
                            .show_ui(ui, |ui| {
                                for choice in choices {
                                    ui.selectable_value(&mut selected, choice.clone(), choice);
                                }
                            });
                    }
                    *current = Value::String(selected);
                }
                InteractionKind::Form { fields } => {
                    for field in fields {
                        ui.horizontal(|ui| {
                            ui.label(if field.required {
                                format!("{} *", field.label)
                            } else {
                                field.label.clone()
                            });
                            let value = values
                                .entry(field.key.clone())
                                .or_insert_with(|| default_field_value(&field.kind));
                            render_field(ui, request.id, &field.kind, value);
                        });
                    }
                }
            }
            let submitted = match &request.kind {
                InteractionKind::Question { .. } => values
                    .get("answer")
                    .cloned()
                    .unwrap_or_else(|| Value::String(String::new())),
                InteractionKind::Form { .. } => Value::Object(values.clone()),
            };
            let valid = request.validate_response(&submitted).is_ok();
            ui.horizontal(|ui| {
                if ui.add_enabled(valid, egui::Button::new("Submit")).clicked() {
                    self.emit(AppCommand::SubmitInteraction {
                        interaction_id: request.id,
                        values: submitted,
                    });
                }
                if ui.button("Cancel").clicked() {
                    self.emit(AppCommand::CancelInteraction(request.id));
                }
            });
        });
    }

    fn settings(&mut self, ctx: &egui::Context) {
        if self.show_settings {
            let mut clear_activity = false;
            let mut clear_session = false;
            egui::Window::new("Settings")
                .open(&mut self.show_settings)
                .show(ctx, |ui| {
                    ui.heading("Appearance and panels");
                    ui.label("Appearance changes are immediate and stored locally.");
                    ui.separator();
                    ui.heading("Provider and privacy");
                    ui.label("GitHub Copilot uses remote/cloud processing. Selected context and allowed tool results may be sent to the provider. Activity records actual local reads and disclosures.");
                    ui.label("Credentials come from approved authentication sources and are never displayed or saved in workspace files.");
                    ui.separator();
                    ui.heading("Local retention");
                    clear_activity = ui.button("Clear local Activity").clicked();
                    clear_session = ui
                        .add_enabled(
                            self.view.active_session.is_some(),
                            egui::Button::new("Clear active session history"),
                        )
                        .clicked();
                });
            if clear_activity {
                self.emit(AppCommand::ClearActivity);
            }
            if clear_session && let Some(session) = self.view.active_session {
                self.emit(AppCommand::ClearSession(session));
            }
        }
    }

    fn sessions(&mut self, ctx: &egui::Context) {
        if !self.show_sessions {
            return;
        }
        let mut open = self.show_sessions;
        let mut commands = Vec::new();
        egui::Window::new("Manage local sessions")
            .open(&mut open)
            .show(ctx, |ui| {
                if let Some(active) = self.view.active_session {
                    ui.label("Rename the active session");
                    if self.rename_title.is_empty() {
                        self.rename_title = self
                            .view
                            .sessions
                            .iter()
                            .find(|session| session.id == active)
                            .map(|session| session.title.clone())
                            .unwrap_or_default();
                    }
                    ui.text_edit_singleline(&mut self.rename_title);
                    if ui
                        .add_enabled(
                            !self.rename_title.trim().is_empty(),
                            egui::Button::new("Rename"),
                        )
                        .clicked()
                    {
                        commands.push(AppCommand::RenameSession(
                            active,
                            self.rename_title.trim().to_owned(),
                        ));
                    }
                }
                ui.separator();
                for session in self.view.sessions.clone() {
                    ui.horizontal(|ui| {
                        ui.label(&session.title);
                        if self.view.active_session == Some(session.id) {
                            ui.small("Active");
                        } else if self.pending_delete == Some(session.id) {
                            ui.label("Delete this local session?");
                            if ui.button("Confirm delete").clicked() {
                                commands.push(AppCommand::ConfirmDeleteSession(session.id));
                                self.pending_delete = None;
                            }
                            if ui.button("Keep").clicked() {
                                self.pending_delete = None;
                            }
                        } else if ui.button("Delete…").clicked() {
                            self.pending_delete = Some(session.id);
                        }
                    });
                }
            });
        self.show_sessions = open;
        for command in commands {
            self.emit(command);
        }
    }
}

impl eframe::App for WispApp {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.drain_events();
        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::O)) {
            self.emit(AppCommand::OpenWorkspace);
        }
        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::N)) {
            self.emit(AppCommand::CreateSession);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape))
            && let Some((operation, _)) = self.view.active_operation
        {
            self.emit(AppCommand::CancelOperation(operation));
        }
        if ctx.input(|input| input.viewport().close_requested()) && !self.view.shutdown_ready {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.shutdown_requested {
                self.emit(AppCommand::ShutdownRequested);
                self.shutdown_requested = true;
            }
        }
        if self.view.shutdown_ready {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        apply_theme(&ctx, self.view.theme);
        let mode = LayoutMode::for_width(
            ui.available_width(),
            self.view.resources_visible,
            self.view.activity_visible,
        );
        self.header(ui);
        if mode.show_resources {
            self.resources(ui);
        }
        if mode.show_activity {
            self.activity(ui);
        }
        self.composer_panel(ui);
        self.central(ui);
        self.settings(&ctx);
        self.sessions(&ctx);
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: Theme) {
    match theme {
        Theme::Light => ctx.set_visuals(egui::Visuals::light()),
        Theme::Dark => ctx.set_visuals(egui::Visuals::dark()),
    }
}

pub fn render_artefact(ui: &mut egui::Ui, artefact: &UiArtefact) {
    if let Err(error) = artefact.validate() {
        ui.group(|ui| {
            ui.label(RichText::new("Unsupported content").strong());
            ui.label(error);
        });
        return;
    }
    match &artefact.kind {
        UiArtefactKind::Markdown { text } => render_markdown(ui, text),
        UiArtefactKind::Progress {
            label,
            completed,
            total,
        } => {
            ui.label(label);
            match (completed, total) {
                (Some(done), Some(total)) if *total > 0 => {
                    ui.add(
                        egui::ProgressBar::new(*done as f32 / *total as f32)
                            .text(format!("{done} of {total}")),
                    );
                }
                _ => {
                    ui.spinner();
                }
            }
        }
        UiArtefactKind::Notification { level, message } => {
            let color = match level {
                NotificationLevel::Information => ui.visuals().text_color(),
                NotificationLevel::Warning => Color32::YELLOW,
                NotificationLevel::Success => Color32::GREEN,
                NotificationLevel::Error => ui.visuals().error_fg_color,
            };
            ui.label(RichText::new(message).color(color));
        }
        UiArtefactKind::Table { columns, rows } => {
            egui::ScrollArea::horizontal().show(ui, |ui| {
                egui::Grid::new(artefact.id).striped(true).show(ui, |ui| {
                    for column in columns {
                        ui.strong(column);
                    }
                    ui.end_row();
                    for row in rows {
                        for cell in row {
                            ui.label(cell);
                        }
                        ui.end_row();
                    }
                });
            });
            if ui.button("Copy as TSV").clicked() {
                let mut tsv = columns.join("\t");
                for row in rows {
                    tsv.push('\n');
                    tsv.push_str(&row.join("\t"));
                }
                ui.ctx().copy_text(tsv);
            }
        }
        UiArtefactKind::RasterDiagram {
            bytes, description, ..
        } => {
            ui.label(RichText::new("Diagram").strong());
            ui.label(description);
            match decode_raster(bytes) {
                Ok(image) => {
                    let texture = ui.ctx().load_texture(
                        format!("wisp-artefact-{}-{}", artefact.id, artefact.revision),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    ui.add(egui::Image::new((texture.id(), texture.size_vec2())).max_width(640.0));
                }
                Err(message) => {
                    ui.label(RichText::new("Diagram preview unavailable").strong());
                    ui.small(message);
                }
            }
        }
        UiArtefactKind::SvgFallback {
            source,
            description,
        } => {
            ui.label(RichText::new("Diagram source (safe fallback)").strong());
            ui.label(description);
            ui.monospace(source);
        }
        UiArtefactKind::FileProposal {
            target,
            before,
            after,
            ..
        } => {
            ui.label(RichText::new(format!("Proposed change: {target}")).strong());
            let before = before.as_deref().unwrap_or("");
            egui::ScrollArea::both().max_height(320.0).show(ui, |ui| {
                for change in TextDiff::from_lines(before, after).iter_all_changes() {
                    let color = match change.tag() {
                        ChangeTag::Delete => Color32::LIGHT_RED,
                        ChangeTag::Insert => Color32::LIGHT_GREEN,
                        ChangeTag::Equal => ui.visuals().text_color(),
                    };
                    ui.monospace(RichText::new(format!("{change}")).color(color));
                }
            });
        }
        UiArtefactKind::Unsupported {
            title,
            safe_description,
        } => {
            ui.group(|ui| {
                ui.label(RichText::new(title).strong());
                ui.label(safe_description);
            });
        }
    }
}

fn decode_raster(bytes: &[u8]) -> Result<egui::ColorImage, &'static str> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "The image format could not be identified safely.")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4_096);
    limits.max_image_height = Some(4_096);
    limits.max_alloc = Some(64 * 1_024 * 1_024);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|_| "The raster data is invalid or exceeds safe limits.")?
        .to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        size,
        decoded.as_raw(),
    ))
}

fn render_markdown(ui: &mut egui::Ui, markdown: &str) {
    let parser = Parser::new_ext(
        markdown,
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH,
    );
    let mut text = String::new();
    let mut heading = false;
    let mut code_block = false;
    let mut link_target: Option<String> = None;
    for event in parser {
        match event {
            Event::Start(Tag::Heading { .. }) => {
                heading = true;
            }
            Event::End(TagEnd::Heading(_)) => {
                ui.heading(text.trim());
                text.clear();
                heading = false;
            }
            Event::Start(Tag::CodeBlock(_)) => {
                if !text.trim().is_empty() {
                    ui.label(text.trim());
                    text.clear();
                }
                code_block = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                let code = text.clone();
                ui.group(|ui| {
                    ui.monospace(&code);
                    if ui.button("Copy code").clicked() {
                        ui.ctx().copy_text(code);
                    }
                });
                text.clear();
                code_block = false;
            }
            Event::Text(value) | Event::Code(value) => text.push_str(&value),
            Event::SoftBreak | Event::HardBreak => text.push('\n'),
            Event::Start(Tag::Link { dest_url, .. }) => {
                if !text.trim().is_empty() {
                    ui.label(text.trim());
                    text.clear();
                }
                link_target = Some(dest_url.into_string());
            }
            Event::End(TagEnd::Link) => {
                if let Some(destination) = link_target.take() {
                    let label = if text.trim().is_empty() {
                        destination.as_str()
                    } else {
                        text.trim()
                    };
                    render_external_link(ui, label, &destination);
                    text.clear();
                }
            }
            Event::End(TagEnd::Paragraph) | Event::End(TagEnd::Item) => {
                if !text.trim().is_empty() {
                    if heading {
                        ui.heading(text.trim());
                    } else if code_block {
                    } else {
                        ui.label(text.trim());
                    }
                    text.clear();
                }
            }
            _ => {}
        }
    }
    if !text.trim().is_empty() {
        ui.label(text.trim());
    }
}

fn render_external_link(ui: &mut egui::Ui, label: &str, destination: &str) {
    let confirmation = egui::Id::new(("wisp-external-link", destination));
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{label} — external destination: {destination}"));
        if ui.button("Open external link…").clicked() {
            ui.ctx()
                .data_mut(|data| data.insert_temp(confirmation, true));
        }
        if ui.button("Copy destination").clicked() {
            ui.ctx().copy_text(destination.to_owned());
        }
    });
    if ui
        .ctx()
        .data(|data| data.get_temp::<bool>(confirmation))
        .unwrap_or(false)
    {
        ui.group(|ui| {
            ui.label(format!(
                "Leave WISP and open this destination? {destination}"
            ));
            if ui.button("Confirm open").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(destination));
                ui.ctx()
                    .data_mut(|data| data.insert_temp(confirmation, false));
            }
            if ui.button("Cancel").clicked() {
                ui.ctx()
                    .data_mut(|data| data.insert_temp(confirmation, false));
            }
        });
    }
}

fn default_field_value(kind: &FieldKind) -> Value {
    match kind {
        FieldKind::Boolean => Value::Bool(false),
        FieldKind::Integer | FieldKind::Number => Value::from(0),
        _ => Value::String(String::new()),
    }
}
fn render_field(ui: &mut egui::Ui, id: InteractionId, kind: &FieldKind, value: &mut Value) {
    match kind {
        FieldKind::ShortText | FieldKind::LongText => {
            let mut text = value.as_str().unwrap_or_default().to_owned();
            if matches!(kind, FieldKind::LongText) {
                ui.text_edit_multiline(&mut text);
            } else {
                ui.text_edit_singleline(&mut text);
            }
            *value = Value::String(text);
        }
        FieldKind::Boolean => {
            let mut checked = value.as_bool().unwrap_or(false);
            ui.checkbox(&mut checked, "Yes");
            *value = Value::Bool(checked);
        }
        FieldKind::Integer => {
            let mut number = value.as_i64().unwrap_or_default();
            ui.add(egui::DragValue::new(&mut number));
            *value = Value::from(number);
        }
        FieldKind::Number => {
            let mut number = value.as_f64().unwrap_or_default();
            ui.add(egui::DragValue::new(&mut number));
            *value = Value::from(number);
        }
        FieldKind::SingleChoice(choices) => {
            let mut selected = value.as_str().unwrap_or_default().to_owned();
            egui::ComboBox::from_id_salt((id, choices.len()))
                .selected_text(if selected.is_empty() {
                    "Choose…"
                } else {
                    &selected
                })
                .show_ui(ui, |ui| {
                    for choice in choices {
                        ui.selectable_value(&mut selected, choice.clone(), choice);
                    }
                });
            *value = Value::String(selected);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn responsive_collapse_order_preserves_central_surface() {
        assert_eq!(
            LayoutMode::for_width(1_200.0, true, true),
            LayoutMode {
                show_resources: true,
                show_activity: true
            }
        );
        assert_eq!(
            LayoutMode::for_width(900.0, true, true),
            LayoutMode {
                show_resources: true,
                show_activity: false
            }
        );
        assert_eq!(
            LayoutMode::for_width(600.0, true, true),
            LayoutMode {
                show_resources: false,
                show_activity: false
            }
        );
    }
    #[test]
    fn workbench_defaults_and_theme_are_explicit() {
        let view = UiViewState::default();
        assert!(view.resources_visible);
        assert!(!view.activity_visible);
        assert_eq!(view.theme, Theme::Light);

        let context = egui::Context::default();
        apply_theme(&context, Theme::Dark);
        assert!(context.style_of(context.theme()).visuals.dark_mode);
        apply_theme(&context, Theme::Light);
        assert!(!context.style_of(context.theme()).visuals.dark_mode);
    }

    #[test]
    fn raster_decoder_enforces_format_and_dimension_limits() {
        assert!(decode_raster(b"not an image").is_err());
        let icon = include_bytes!("../../../packaging/assets/wisp-icon.png");
        let decoded = decode_raster(icon).unwrap();
        assert!(decoded.size[0] <= 4_096);
        assert!(decoded.size[1] <= 4_096);
    }

    #[test]
    fn form_controls_have_typed_safe_defaults() {
        assert_eq!(default_field_value(&FieldKind::Boolean), Value::Bool(false));
        assert_eq!(default_field_value(&FieldKind::Integer), Value::from(0));
        assert_eq!(default_field_value(&FieldKind::Number), Value::from(0));
        assert_eq!(
            default_field_value(&FieldKind::SingleChoice(vec!["a".into()])),
            Value::String(String::new())
        );
    }
}
