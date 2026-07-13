//! Versioned, crash-tolerant WISP-owned persistence.

use directories::ProjectDirs;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tempfile::NamedTempFile;
use thiserror::Error;
use time::OffsetDateTime;
use tokio::sync::Mutex as AsyncMutex;
use wisp_domain::{
    ActivityEntry, MessageRecord, ModelId, OperationRecord, ProviderId, ProviderSessionRef,
    SessionId, SessionRecord, UiArtefact, WorkspaceId,
};

pub const RECENT_WORKSPACE_LIMIT: usize = 10;
pub const SETTINGS_SCHEMA: u32 = 1;

#[derive(Clone, Debug, Error)]
pub enum PersistenceError {
    #[error("application directories are unavailable")]
    DirectoriesUnavailable,
    #[error("local state could not be read or written: {0}")]
    Io(String),
    #[error("local state is damaged: {0}")]
    Corrupt(String),
    #[error("stored schema version {found} is newer than supported version {supported}")]
    UnsupportedVersion { found: u32, supported: u32 },
    #[error("session deletion requires explicit confirmation")]
    ConfirmationRequired,
}
impl From<std::io::Error> for PersistenceError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value.kind().to_string())
    }
}
impl From<serde_json::Error> for PersistenceError {
    fn from(_: serde_json::Error) -> Self {
        Self::Corrupt("invalid JSON".into())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppPaths {
    pub data: PathBuf,
    pub cache: PathBuf,
    pub logs: PathBuf,
    pub runtime: PathBuf,
}
impl AppPaths {
    pub fn resolve() -> Result<Self, PersistenceError> {
        let project = ProjectDirs::from("com", "WISP", "WISP")
            .ok_or(PersistenceError::DirectoriesUnavailable)?;
        let cache = project.cache_dir().to_path_buf();
        Ok(Self {
            data: project.data_dir().to_path_buf(),
            logs: project.data_dir().join("logs"),
            runtime: cache.join("runtime"),
            cache,
        })
    }
    pub fn under(base: impl AsRef<Path>) -> Self {
        let base = base.as_ref();
        Self {
            data: base.join("data"),
            cache: base.join("cache"),
            logs: base.join("logs"),
            runtime: base.join("runtime"),
        }
    }
    pub fn ensure(&self) -> Result<(), PersistenceError> {
        for path in [&self.data, &self.cache, &self.logs, &self.runtime] {
            fs::create_dir_all(path)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Settings {
    pub schema_version: u32,
    pub theme: ThemePreference,
    pub resources_visible: bool,
    pub activity_visible: bool,
    pub recent_provider: Option<ProviderId>,
    pub recent_model: Option<ModelId>,
    pub hidden_resource_names: Vec<String>,
    pub detailed_activity: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA,
            theme: ThemePreference::System,
            resources_visible: true,
            activity_visible: false,
            recent_provider: None,
            recent_model: None,
            hidden_resource_names: vec![".git".into(), "target".into(), "node_modules".into()],
            detailed_activity: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RecentWorkspace {
    pub workspace_id: WorkspaceId,
    pub path: PathBuf,
    pub display_name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct AppState {
    pub schema_version: u32,
    pub last_workspace: Option<RecentWorkspace>,
    pub last_session: Option<SessionId>,
    pub recent_workspaces: Vec<RecentWorkspace>,
}
impl AppState {
    pub fn remember_workspace(&mut self, workspace: RecentWorkspace) {
        self.schema_version = SETTINGS_SCHEMA;
        self.recent_workspaces
            .retain(|candidate| candidate.path != workspace.path);
        self.recent_workspaces.insert(0, workspace.clone());
        self.recent_workspaces.truncate(RECENT_WORKSPACE_LIMIT);
        self.last_workspace = Some(workspace);
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderRecord {
    pub schema_version: u32,
    pub provider: ProviderId,
    pub sdk_version: String,
    pub model: Option<ModelId>,
    pub continuation: ProviderSessionRef,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

pub fn atomic_json_replace<T: Serialize>(path: &Path, value: &T) -> Result<(), PersistenceError> {
    let parent = path
        .parent()
        .ok_or_else(|| PersistenceError::Io("invalid state path".into()))?;
    fs::create_dir_all(parent)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut temporary, value)?;
    temporary.write_all(b"\n")?;
    temporary.as_file_mut().flush()?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| PersistenceError::Io(error.error.kind().to_string()))?;
    if let Ok(directory) = OpenOptions::new().read(true).open(parent) {
        let _ = directory.sync_all();
    }
    Ok(())
}

pub fn load_versioned_json<T: DeserializeOwned>(path: &Path) -> Result<T, PersistenceError> {
    let mut bytes = Vec::new();
    File::open(path)?.read_to_end(&mut bytes)?;
    let value: Value = serde_json::from_slice(&bytes)?;
    let version = value
        .get("schema_version")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    if version > SETTINGS_SCHEMA {
        return Err(PersistenceError::UnsupportedVersion {
            found: version,
            supported: SETTINGS_SCHEMA,
        });
    }
    let migrated = migrate_value(value, version)?;
    Ok(serde_json::from_value(migrated)?)
}

fn migrate_value(mut value: Value, from: u32) -> Result<Value, PersistenceError> {
    match from {
        SETTINGS_SCHEMA => Ok(value),
        0 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| PersistenceError::Corrupt("record root is not an object".into()))?;
            object.insert("schema_version".into(), Value::from(SETTINGS_SCHEMA));
            Ok(value)
        }
        found => Err(PersistenceError::UnsupportedVersion {
            found,
            supported: SETTINGS_SCHEMA,
        }),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JsonlRecovery {
    pub incomplete_tail_ignored: bool,
    pub duplicate_ids_ignored: usize,
}

pub fn append_jsonl<T: Serialize>(path: &Path, record: &T) -> Result<(), PersistenceError> {
    let parent = path
        .parent()
        .ok_or_else(|| PersistenceError::Io("invalid history path".into()))?;
    fs::create_dir_all(parent)?;
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    serde_json::to_writer(&mut file, record)?;
    file.write_all(b"\n")?;
    file.flush()?;
    file.sync_data()?;
    Ok(())
}

pub fn read_jsonl<T: DeserializeOwned>(
    path: &Path,
) -> Result<(Vec<T>, JsonlRecovery), PersistenceError> {
    if !path.exists() {
        return Ok((
            vec![],
            JsonlRecovery {
                incomplete_tail_ignored: false,
                duplicate_ids_ignored: 0,
            },
        ));
    }
    let bytes = fs::read(path)?;
    let ends_with_newline = bytes.ends_with(b"\n");
    let lines: Vec<_> = bytes.split(|byte| *byte == b'\n').collect();
    let mut records = Vec::new();
    let mut seen = HashSet::new();
    let mut duplicates = 0;
    let mut incomplete = false;
    for (index, line) in lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        let value: Value = match serde_json::from_slice(line) {
            Ok(value) => value,
            Err(_) if index == lines.len() - 1 && !ends_with_newline => {
                incomplete = true;
                break;
            }
            Err(_) => {
                return Err(PersistenceError::Corrupt(format!(
                    "invalid JSONL record {}",
                    index + 1
                )));
            }
        };
        if let Some(id) = value.get("id").and_then(Value::as_str)
            && !seen.insert(id.to_owned())
        {
            duplicates += 1;
            continue;
        }
        records.push(serde_json::from_value(value)?);
    }
    Ok((
        records,
        JsonlRecovery {
            incomplete_tail_ignored: incomplete,
            duplicate_ids_ignored: duplicates,
        },
    ))
}

#[derive(Clone)]
pub struct SessionStore {
    paths: AppPaths,
    writers: Arc<Mutex<HashMap<SessionId, Arc<AsyncMutex<()>>>>>,
}
impl SessionStore {
    pub fn new(paths: AppPaths) -> Result<Self, PersistenceError> {
        paths.ensure()?;
        Ok(Self {
            paths,
            writers: Arc::new(Mutex::new(HashMap::new())),
        })
    }
    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }
    fn session_dir(&self, workspace: WorkspaceId, session: SessionId) -> PathBuf {
        self.paths
            .data
            .join("workspaces")
            .join(workspace.to_string())
            .join("sessions")
            .join(session.to_string())
    }
    fn writer(&self, session: SessionId) -> Arc<AsyncMutex<()>> {
        self.writers
            .lock()
            .expect("writer map poisoned")
            .entry(session)
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), PersistenceError> {
        atomic_json_replace(&self.paths.data.join("settings.json"), settings)
    }
    pub fn load_settings(&self) -> Result<Settings, PersistenceError> {
        let path = self.paths.data.join("settings.json");
        if path.exists() {
            load_versioned_json(&path)
        } else {
            Ok(Settings::default())
        }
    }
    pub fn save_app_state(&self, state: &AppState) -> Result<(), PersistenceError> {
        atomic_json_replace(&self.paths.data.join("app-state.json"), state)
    }
    pub fn load_app_state(&self) -> Result<AppState, PersistenceError> {
        let path = self.paths.data.join("app-state.json");
        if path.exists() {
            load_versioned_json(&path)
        } else {
            Ok(AppState {
                schema_version: SETTINGS_SCHEMA,
                ..AppState::default()
            })
        }
    }

    pub fn create_session(&self, session: &SessionRecord) -> Result<(), PersistenceError> {
        let directory = self.session_dir(session.workspace_id, session.id);
        fs::create_dir_all(directory.join("artefacts"))?;
        atomic_json_replace(&directory.join("session.json"), session)
    }
    pub fn load_session(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
    ) -> Result<SessionRecord, PersistenceError> {
        let directory = self.session_dir(workspace, session);
        let mut record: SessionRecord = load_versioned_json(&directory.join("session.json"))?;
        let (appended, _) = read_jsonl::<MessageRecord>(&directory.join("messages.jsonl"))?;
        let mut ids: HashSet<_> = record.messages.iter().map(|message| message.id).collect();
        record.messages.extend(
            appended
                .into_iter()
                .filter(|message| ids.insert(message.id)),
        );
        let artefact_dir = directory.join("artefacts");
        if artefact_dir.exists() {
            for entry in fs::read_dir(artefact_dir)? {
                let path = entry?.path();
                if path.extension().and_then(|value| value.to_str()) != Some("json") {
                    continue;
                }
                let artefact: UiArtefact = load_versioned_json(&path)?;
                if let Some(existing) = record
                    .artefacts
                    .iter_mut()
                    .find(|candidate| candidate.id == artefact.id)
                {
                    if artefact.revision >= existing.revision {
                        *existing = artefact;
                    }
                } else {
                    record.artefacts.push(artefact);
                }
            }
        }
        record.messages.sort_by_key(|message| message.created_at);
        Ok(record)
    }
    pub fn rename_session(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        title: impl Into<String>,
    ) -> Result<(), PersistenceError> {
        let mut record = self.load_session(workspace, session)?;
        record.title = title.into();
        record.updated_at = OffsetDateTime::now_utc();
        self.create_session(&record)
    }
    pub fn delete_session(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        confirmed: bool,
    ) -> Result<(), PersistenceError> {
        if !confirmed {
            return Err(PersistenceError::ConfirmationRequired);
        }
        fs::remove_dir_all(self.session_dir(workspace, session))?;
        Ok(())
    }
    pub fn list_sessions(&self, workspace: WorkspaceId) -> Result<SessionScan, PersistenceError> {
        let root = self
            .paths
            .data
            .join("workspaces")
            .join(workspace.to_string())
            .join("sessions");
        if !root.exists() {
            return Ok(SessionScan::default());
        }
        let mut scan = SessionScan::default();
        for entry in fs::read_dir(root)? {
            let path = entry?.path().join("session.json");
            match load_versioned_json(&path) {
                Ok(record) => scan.sessions.push(record),
                Err(error) => scan.corrupt.push((path, error.to_string())),
            }
        }
        scan.sessions
            .sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
        Ok(scan)
    }
    pub async fn append_message<T: Serialize + Send + Sync>(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        message: &T,
    ) -> Result<(), PersistenceError> {
        let writer = self.writer(session);
        let _guard = writer.lock().await;
        append_jsonl(
            &self.session_dir(workspace, session).join("messages.jsonl"),
            message,
        )
    }
    pub async fn append_activity(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        entry: &ActivityEntry,
    ) -> Result<(), PersistenceError> {
        let writer = self.writer(session);
        let _guard = writer.lock().await;
        append_jsonl(
            &self.session_dir(workspace, session).join("activity.jsonl"),
            entry,
        )
    }
    pub fn load_activity(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
    ) -> Result<Vec<ActivityEntry>, PersistenceError> {
        let (mut entries, _) = read_jsonl::<ActivityEntry>(
            &self.session_dir(workspace, session).join("activity.jsonl"),
        )?;
        entries.sort_by_key(|entry| entry.timestamp);
        Ok(entries)
    }
    pub async fn append_operation(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        operation: &OperationRecord,
    ) -> Result<(), PersistenceError> {
        let writer = self.writer(session);
        let _guard = writer.lock().await;
        append_jsonl(
            &self
                .session_dir(workspace, session)
                .join("operations.jsonl"),
            operation,
        )
    }
    pub fn save_provider(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        record: &ProviderRecord,
    ) -> Result<(), PersistenceError> {
        atomic_json_replace(
            &self.session_dir(workspace, session).join("provider.json"),
            record,
        )
    }
    pub fn load_provider(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
    ) -> Result<ProviderRecord, PersistenceError> {
        load_versioned_json(&self.session_dir(workspace, session).join("provider.json"))
    }
    pub fn save_artefact(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        artefact: &UiArtefact,
    ) -> Result<(), PersistenceError> {
        atomic_json_replace(
            &self
                .session_dir(workspace, session)
                .join("artefacts")
                .join(format!("{}.json", artefact.id)),
            artefact,
        )
    }
    pub fn clear_session_history(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
    ) -> Result<(), PersistenceError> {
        let mut record = self.load_session(workspace, session)?;
        record.messages.clear();
        record.artefacts.clear();
        self.create_session(&record)?;
        let directory = self.session_dir(workspace, session);
        for path in [
            directory.join("messages.jsonl"),
            directory.join("activity.jsonl"),
            directory.join("operations.jsonl"),
            directory.join("provider.json"),
        ] {
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        let artefacts = directory.join("artefacts");
        if artefacts.exists() {
            fs::remove_dir_all(&artefacts)?;
        }
        fs::create_dir_all(artefacts)?;
        Ok(())
    }
    pub fn clear_activity(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
    ) -> Result<(), PersistenceError> {
        let path = self.session_dir(workspace, session).join("activity.jsonl");
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }
    pub async fn flush_session(&self, session: SessionId) {
        let writer = self.writer(session);
        let guard = writer.lock().await;
        drop(guard);
    }
}

#[derive(Clone, Debug, Default)]
pub struct SessionScan {
    pub sessions: Vec<SessionRecord>,
    pub corrupt: Vec<(PathBuf, String)>,
}

/// Retain at most `max_files` diagnostic logs, oldest first by modification time.
pub fn enforce_log_retention(log_dir: &Path, max_files: usize) -> Result<(), PersistenceError> {
    if !log_dir.exists() {
        return Ok(());
    }
    let mut files: Vec<_> = fs::read_dir(log_dir)?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .collect();
    files.sort_by_key(|entry| entry.metadata().and_then(|meta| meta.modified()).ok());
    let remove_count = files.len().saturating_sub(max_files);
    for entry in files.into_iter().take(remove_count) {
        fs::remove_file(entry.path())?;
    }
    Ok(())
}
