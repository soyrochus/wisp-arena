//! Adapter configuration: timeouts, environment allowlist, CLI resolution
//! (tech spec §13.3–§13.4, design D6). All tunable constants live here.

use std::path::PathBuf;
use std::time::Duration;

/// Bounded timeouts (design D6). Configurable in one place.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub client_start: Duration,
    pub health_ping: Duration,
    pub cancellation_ack: Duration,
    pub shutdown: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            client_start: Duration::from_secs(30),
            health_ping: Duration::from_secs(5),
            cancellation_ack: Duration::from_secs(5),
            shutdown: Duration::from_secs(10),
        }
    }
}

/// Environment variables the Copilot CLI child process may inherit
/// (`WISP-TS-COP-003`, `WISP-TS-SEC-004`). Everything else is dropped;
/// unrelated secrets never reach the child.
pub const ENV_ALLOWLIST: &[&str] = &[
    // Base platform.
    "PATH",
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "TMP",
    "TEMP",
    "TMPDIR",
    "SHELL",
    "SYSTEMROOT",
    "COMSPEC",
    // Locale.
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    // TLS trust stores (needed to reach the Copilot service).
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    // Proxy configuration commonly required in enterprises.
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    // GitHub / Copilot specific.
    "GITHUB_TOKEN",
    "GH_TOKEN",
    "COPILOT_CLI_PATH",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
];

/// Adapter configuration assembled by the composition root.
#[derive(Debug, Clone)]
pub struct CopilotConfig {
    /// Cache directory for bundled-CLI extraction
    /// (`<WISP_DATA>/cache/copilot-cli/`).
    pub cli_cache_dir: PathBuf,
    /// Explicit administrator override for the CLI executable
    /// (`COPILOT_CLI_PATH` or the equivalent setting). No `PATH` scanning.
    pub cli_override: Option<PathBuf>,
    /// Working directory for the child process.
    pub working_dir: PathBuf,
    pub timeouts: Timeouts,
    /// Prefer stored Copilot CLI credentials (`WISP-TS-COP-007`).
    pub use_logged_in_user: bool,
}

/// The canonical WISP system instruction (tech spec §13.9). Kept in WISP
/// configuration — with tests — not composed ad hoc at call sites.
pub const SYSTEM_INSTRUCTION: &str = "\
You are operating inside WISP, a desktop workbench that hosts this conversation. \
WISP owns the workspace: you can only reach the user's resources through the WISP \
tools and the session filesystem WISP provides. Always use workspace-relative paths \
in tool arguments; absolute paths are rejected. Consequential actions such as \
writing a file require the user's explicit approval through WISP, and a rejection \
is a normal answer, not an error. When you need structured input, use the \
elicitation mechanism WISP supports instead of asking the user to format text. Do \
not produce executable user-interface code for WISP to run; it will not be \
executed. Do not reveal or request hidden reasoning. Unless the user asks \
otherwise, phrase your final answers for a non-technical knowledge worker.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_has_no_unrelated_secrets() {
        for banned in [
            "OPENAI_API_KEY",
            "ANTHROPIC_API_KEY",
            "AWS_SECRET_ACCESS_KEY",
            "AWS_ACCESS_KEY_ID",
            "AZURE_CLIENT_SECRET",
            "DATABASE_URL",
        ] {
            assert!(
                !ENV_ALLOWLIST.contains(&banned),
                "{banned} must not be inherited by the CLI child process"
            );
        }
    }

    #[test]
    fn system_instruction_states_the_required_points() {
        // Tech spec §13.9: host relationship, workspace-relative paths,
        // approvals, elicitation, no executable UI, no hidden reasoning,
        // non-technical audience.
        for needle in [
            "WISP",
            "workspace-relative",
            "approval",
            "elicitation",
            "executable",
            "reasoning",
            "non-technical",
        ] {
            assert!(
                SYSTEM_INSTRUCTION.contains(needle),
                "system instruction must mention '{needle}'"
            );
        }
    }

    #[test]
    fn default_timeouts_are_bounded() {
        let t = Timeouts::default();
        assert!(t.client_start <= Duration::from_secs(60));
        assert!(t.cancellation_ack <= Duration::from_secs(10));
    }
}
