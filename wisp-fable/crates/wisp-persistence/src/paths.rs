//! Platform data directory layout (tech spec §18.1).
//!
//! Resolved through the `directories` crate (`ProjectDirs::from("com",
//! "wisp", "wisp")`, design D3). `WISP_DATA_DIR` overrides the root for
//! tests and portable deployments.

use std::path::{Path, PathBuf};

use wisp_domain::{SessionId, WispError, WispErrorKind, WorkspaceId};

#[derive(Debug, Clone)]
pub struct DataDirs {
    root: PathBuf,
}

impl DataDirs {
    /// Resolve the platform default (or the `WISP_DATA_DIR` override).
    pub fn resolve() -> Result<Self, WispError> {
        if let Ok(dir) = std::env::var("WISP_DATA_DIR") {
            return Ok(Self { root: dir.into() });
        }
        let dirs = directories::ProjectDirs::from("com", "wisp", "wisp").ok_or_else(|| {
            WispError::new(
                WispErrorKind::Configuration,
                "No usable application data directory could be determined",
            )
        })?;
        Ok(Self {
            root: dirs.data_dir().to_path_buf(),
        })
    }

    /// Use an explicit root (tests).
    #[must_use]
    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn settings_file(&self) -> PathBuf {
        self.root.join("config/settings.json")
    }

    #[must_use]
    pub fn app_state_file(&self) -> PathBuf {
        self.root.join("state/app-state.json")
    }

    #[must_use]
    pub fn sessions_dir(&self) -> PathBuf {
        self.root.join("sessions")
    }

    #[must_use]
    pub fn workspace_sessions_dir(&self, workspace: WorkspaceId) -> PathBuf {
        self.sessions_dir().join(workspace.to_string())
    }

    #[must_use]
    pub fn session_dir(&self, workspace: WorkspaceId, session: SessionId) -> PathBuf {
        self.workspace_sessions_dir(workspace).join(session.to_string())
    }

    #[must_use]
    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }

    #[must_use]
    pub fn copilot_cli_cache_dir(&self) -> PathBuf {
        self.cache_dir().join("copilot-cli")
    }

    #[must_use]
    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }
}
