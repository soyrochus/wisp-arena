//! Settings and application state (tech spec §19).
//!
//! Credentials are never serialised here (`WISP-SEC-CRED-001`); secret
//! fields do not exist in these structures at all.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use wisp_domain::{ModelId, ProviderId, SessionId, WispError, WorkspaceId};

use crate::atomic_write::{check_schema_version, read_json, write_json_atomic};
use crate::paths::DataDirs;
use crate::SCHEMA_VERSION;

/// User preferences (`settings.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub schema_version: u32,
    /// `"light"`, `"dark"`, or `"system"`.
    pub theme: String,
    pub resources_panel_visible: bool,
    pub activity_panel_visible: bool,
    pub provider: Option<ProviderId>,
    pub model: Option<ModelId>,
    pub recent_workspaces: Vec<PathBuf>,
    /// Name patterns hidden by default in the resource tree.
    pub hidden_resource_patterns: Vec<String>,
    pub preview_limit_kb: u64,
    /// `"minimal"` or `"detailed"` activity display.
    pub activity_detail: String,
    pub log_level: String,
    /// Administrator override for the Copilot CLI executable.
    pub copilot_cli_path: Option<PathBuf>,
    /// Remote telemetry export; off by default (`WISP-SEC-DATA-008`).
    pub telemetry_export: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            theme: "system".into(),
            resources_panel_visible: true,
            activity_panel_visible: false,
            provider: None,
            model: None,
            recent_workspaces: Vec::new(),
            hidden_resource_patterns: Vec::new(),
            preview_limit_kb: 512,
            activity_detail: "minimal".into(),
            log_level: "info".into(),
            copilot_cli_path: None,
            telemetry_export: false,
        }
    }
}

/// Bounded recent-workspace list length (`WISP-FR-WS-005`).
const MAX_RECENT_WORKSPACES: usize = 10;

/// Registration of a known workspace: stable ID for a directory path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRegistration {
    pub id: WorkspaceId,
    pub path: PathBuf,
    pub name: String,
}

/// Application state (`app-state.json`) — restore data, not preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppState {
    pub schema_version: u32,
    pub workspaces: Vec<WorkspaceRegistration>,
    pub last_workspace: Option<WorkspaceId>,
    pub last_session: Option<SessionId>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            workspaces: Vec::new(),
            last_workspace: None,
            last_session: None,
        }
    }
}

/// Store for settings and app state with atomic replace.
#[derive(Debug, Clone)]
pub struct AppStore {
    dirs: DataDirs,
}

impl AppStore {
    #[must_use]
    pub fn new(dirs: DataDirs) -> Self {
        Self { dirs }
    }

    /// Load settings; a missing file yields defaults, a damaged file is an
    /// error the caller reports (never silently discarded).
    pub fn load_settings(&self) -> Result<Settings, WispError> {
        match read_json::<Settings>(&self.dirs.settings_file())? {
            Some(settings) => {
                check_schema_version(settings.schema_version, "The settings file")?;
                Ok(settings)
            }
            None => Ok(Settings::default()),
        }
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), WispError> {
        write_json_atomic(&self.dirs.settings_file(), settings)
    }

    pub fn load_app_state(&self) -> Result<AppState, WispError> {
        match read_json::<AppState>(&self.dirs.app_state_file())? {
            Some(state) => {
                check_schema_version(state.schema_version, "The application state file")?;
                Ok(state)
            }
            None => Ok(AppState::default()),
        }
    }

    pub fn save_app_state(&self, state: &AppState) -> Result<(), WispError> {
        write_json_atomic(&self.dirs.app_state_file(), state)
    }

    /// Find or create the stable registration for a workspace path.
    pub fn register_workspace(
        &self,
        state: &mut AppState,
        path: &std::path::Path,
        name: &str,
    ) -> Result<WorkspaceRegistration, WispError> {
        if let Some(existing) = state.workspaces.iter().find(|w| w.path == path) {
            return Ok(existing.clone());
        }
        let registration = WorkspaceRegistration {
            id: WorkspaceId::new(),
            path: path.to_path_buf(),
            name: name.to_owned(),
        };
        state.workspaces.push(registration.clone());
        self.save_app_state(state)?;
        Ok(registration)
    }

    /// Record a workspace as most recently used in settings.
    pub fn touch_recent_workspace(
        &self,
        settings: &mut Settings,
        path: &std::path::Path,
    ) -> Result<(), WispError> {
        settings.recent_workspaces.retain(|p| p != path);
        settings.recent_workspaces.insert(0, path.to_path_buf());
        settings.recent_workspaces.truncate(MAX_RECENT_WORKSPACES);
        self.save_settings(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, AppStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = AppStore::new(DataDirs::at(dir.path().to_path_buf()));
        (dir, store)
    }

    #[test]
    fn defaults_when_missing() {
        let (_dir, store) = store();
        let settings = store.load_settings().unwrap();
        assert_eq!(settings.theme, "system");
        assert!(settings.resources_panel_visible);
        assert!(!settings.activity_panel_visible);
        assert!(!settings.telemetry_export);
    }

    #[test]
    fn settings_round_trip() {
        let (_dir, store) = store();
        let mut settings = Settings::default();
        settings.theme = "dark".into();
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().unwrap().theme, "dark");
    }

    #[test]
    fn damaged_settings_reported_not_defaulted() {
        let (dir, store) = store();
        let file = dir.path().join("config/settings.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "{not json").unwrap();
        assert!(store.load_settings().is_err());
    }

    #[test]
    fn newer_schema_rejected_with_compatibility_error() {
        let (dir, store) = store();
        let file = dir.path().join("config/settings.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, r#"{"schemaVersion": 99}"#).unwrap();
        let err = store.load_settings().unwrap_err();
        assert!(err.summary.contains("newer version"));
    }

    #[test]
    fn recent_workspaces_bounded_and_deduplicated() {
        let (_dir, store) = store();
        let mut settings = Settings::default();
        for i in 0..15 {
            store
                .touch_recent_workspace(&mut settings, std::path::Path::new(&format!("/w{i}")))
                .unwrap();
        }
        store
            .touch_recent_workspace(&mut settings, std::path::Path::new("/w14"))
            .unwrap();
        assert_eq!(settings.recent_workspaces.len(), 10);
        assert_eq!(settings.recent_workspaces[0], PathBuf::from("/w14"));
    }

    #[test]
    fn workspace_registration_is_stable() {
        let (_dir, store) = store();
        let mut state = store.load_app_state().unwrap();
        let a = store
            .register_workspace(&mut state, std::path::Path::new("/data/ws"), "ws")
            .unwrap();
        let b = store
            .register_workspace(&mut state, std::path::Path::new("/data/ws"), "ws")
            .unwrap();
        assert_eq!(a.id, b.id);
    }
}
