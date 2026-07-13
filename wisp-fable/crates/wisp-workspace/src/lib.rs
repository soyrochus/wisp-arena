//! Workspace access layer: canonical path policy, gateway, tree, preview,
//! and change watching (tech spec §14).

pub mod gateway;
pub mod path_policy;
pub mod preview;
pub mod watcher;

pub use gateway::{ApprovedWrite, LocalWorkspaceGateway, ReadLimit, WorkspaceGateway, WriteResult};
pub use path_policy::{PathPolicy, PathPolicyError};
pub use watcher::WorkspaceWatcher;
