//! Local WISP persistence (tech spec §18): platform data directory,
//! settings and app state with atomic replace, per-session records with
//! append-only histories, schema versions, and corruption isolation.
//!
//! Nothing here ever writes into a workspace (`WISP-FR-PERS-007`).

pub mod app_store;
pub mod atomic_write;
pub mod paths;
pub mod session_store;

pub use app_store::{AppState, AppStore, Settings, WorkspaceRegistration};
pub use paths::DataDirs;
pub use session_store::{LoadedSession, SessionStore};

/// Current schema version for all R1 persistence files.
pub const SCHEMA_VERSION: u32 = 1;
