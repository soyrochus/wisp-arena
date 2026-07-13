//! GitHub Copilot provider adapter (tech spec §13).
//!
//! This is the only WISP crate permitted to depend on
//! `github-copilot-sdk` (`WISP-TS-ARCH-001`). SDK types never appear in
//! its public interface; everything crossing the boundary is a
//! provider-neutral `wisp-domain` type.

pub mod config;

pub use config::{CopilotConfig, Timeouts, ENV_ALLOWLIST};
