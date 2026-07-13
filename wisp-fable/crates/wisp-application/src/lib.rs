//! WISP application core.
//!
//! Owns the command/event boundary between the UI and the async runtime,
//! the provider-neutral provider contracts, and (in later phases) the
//! coordinator and brokers. Never depends on egui or a provider SDK
//! (tech spec §8).

pub mod commands;
pub mod events;
pub mod provider;

pub use commands::{AppCommand, SettingsUpdate};
pub use events::{AppEvent, RecentWorkspace, SettingsSnapshot};
pub use provider::{
    AgentEventSink, AgentProvider, AgentRequest, AgentSession, CreateProviderSession,
    OperationHandle, ResumeProviderSession,
};
