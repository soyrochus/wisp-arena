//! Workspace resource types.
//!
//! `ResourcePath` is a *normalised workspace-relative* path (tech spec §14.2).
//! Construction enforces the syntactic half of the boundary rules; the
//! filesystem half (canonicalisation, symlink escape) lives in
//! `wisp-workspace::path_policy`, which is the only place allowed to touch
//! the real filesystem.

use serde::{Deserialize, Serialize};

/// A validated, normalised, workspace-relative path using `/` separators.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ResourcePath(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResourcePathError {
    #[error("path is empty")]
    Empty,
    #[error("absolute paths are not allowed")]
    Absolute,
    #[error("platform prefixes (drive letters, UNC) are not allowed")]
    PlatformPrefix,
    #[error("parent-traversal components are not allowed")]
    Traversal,
    #[error("path contains an invalid component")]
    InvalidComponent,
}

impl ResourcePath {
    /// Validate and normalise untrusted relative-path input
    /// (steps 1–4 of tech spec §14.2).
    pub fn parse(input: &str) -> Result<Self, ResourcePathError> {
        if input.trim().is_empty() {
            return Err(ResourcePathError::Empty);
        }
        // Normalise separators first so `\`-style input is checked uniformly.
        let normalised = input.replace('\\', "/");
        // Windows drive letters (`C:`), UNC (`//server`), and NT prefixes
        // — checked before the plain absolute test so UNC input reports as
        // a platform prefix.
        if normalised.contains(':') || normalised.starts_with("//") {
            return Err(ResourcePathError::PlatformPrefix);
        }
        if normalised.starts_with('/') {
            return Err(ResourcePathError::Absolute);
        }
        let mut parts: Vec<&str> = Vec::new();
        for component in normalised.split('/') {
            match component {
                "" | "." => continue,
                ".." => return Err(ResourcePathError::Traversal),
                c if c.contains('\0') => return Err(ResourcePathError::InvalidComponent),
                c => parts.push(c),
            }
        }
        if parts.is_empty() {
            return Err(ResourcePathError::Empty);
        }
        Ok(Self(parts.join("/")))
    }

    /// The workspace root itself (empty relative path). Only used for
    /// directory listings, never for reads or writes.
    #[must_use]
    pub fn root() -> Self {
        Self(String::new())
    }

    #[must_use]
    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Final path component (file or directory name).
    #[must_use]
    pub fn name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or("")
    }

    /// Iterate over the normalised components.
    pub fn components(&self) -> impl Iterator<Item = &str> {
        self.0.split('/').filter(|c| !c.is_empty())
    }

    /// Child path with an extra validated component.
    pub fn join(&self, component: &str) -> Result<Self, ResourcePathError> {
        let joined = if self.0.is_empty() {
            component.to_owned()
        } else {
            format!("{}/{component}", self.0)
        };
        Self::parse(&joined)
    }
}

impl std::fmt::Display for ResourcePath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl TryFrom<String> for ResourcePath {
    type Error = ResourcePathError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.is_empty() {
            return Ok(Self::root());
        }
        Self::parse(&value)
    }
}

impl From<ResourcePath> for String {
    fn from(value: ResourcePath) -> Self {
        value.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceKind {
    Directory,
    File,
}

/// One entry of a lazy directory listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceEntry {
    pub path: ResourcePath,
    pub kind: ResourceKind,
    pub size_bytes: Option<u64>,
    /// Hidden by default in the tree (internal/transient directories,
    /// `WISP-FR-RES-005`); still listable when the user reveals them.
    pub hidden_by_default: bool,
}

/// A resource attached to a message as explicit context
/// (`WISP-FR-CTX-*`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceReference {
    pub path: ResourcePath,
    pub kind: ResourceKind,
}

/// Bounded read result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceContent {
    pub path: ResourcePath,
    pub text: String,
    /// True when the read stopped at the configured limit.
    pub truncated: bool,
    pub size_bytes: u64,
}

/// Safe preview representation (tech spec §14.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourcePreview {
    Text {
        path: ResourcePath,
        content: String,
        truncated: bool,
        size_bytes: u64,
        language_hint: Option<String>,
    },
    Markdown {
        path: ResourcePath,
        source: String,
        truncated: bool,
        size_bytes: u64,
    },
    Image {
        path: ResourcePath,
        /// Raw encoded image bytes; decoded by the UI's image support.
        bytes: Vec<u8>,
        size_bytes: u64,
    },
    /// Metadata-only fallback for unsupported or oversized resources
    /// (`WISP-FR-RES-012..014`, AC-010).
    Metadata {
        path: ResourcePath,
        size_bytes: Option<u64>,
        detected_type: String,
        explanation: String,
        /// Whether the resource can still be supplied to the provider/tools.
        available_to_tools: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_simple_relative_paths() {
        let p = ResourcePath::parse("reports/summary.md").unwrap();
        assert_eq!(p.as_str(), "reports/summary.md");
        assert_eq!(p.name(), "summary.md");
    }

    #[test]
    fn normalises_backslashes_and_dots() {
        let p = ResourcePath::parse("a\\b\\.\\c.txt").unwrap();
        assert_eq!(p.as_str(), "a/b/c.txt");
    }

    #[test]
    fn rejects_absolute() {
        assert_eq!(
            ResourcePath::parse("/etc/passwd").unwrap_err(),
            ResourcePathError::Absolute
        );
        assert_eq!(
            ResourcePath::parse("\\\\server\\share").unwrap_err(),
            ResourcePathError::PlatformPrefix
        );
    }

    #[test]
    fn rejects_drive_letters() {
        assert_eq!(
            ResourcePath::parse("C:\\Users\\x").unwrap_err(),
            ResourcePathError::PlatformPrefix
        );
        assert_eq!(
            ResourcePath::parse("C:evil.txt").unwrap_err(),
            ResourcePathError::PlatformPrefix
        );
    }

    #[test]
    fn rejects_traversal() {
        assert_eq!(
            ResourcePath::parse("../outside").unwrap_err(),
            ResourcePathError::Traversal
        );
        assert_eq!(
            ResourcePath::parse("a/../../b").unwrap_err(),
            ResourcePathError::Traversal
        );
    }

    #[test]
    fn rejects_empty() {
        assert_eq!(ResourcePath::parse("").unwrap_err(), ResourcePathError::Empty);
        assert_eq!(
            ResourcePath::parse("././.").unwrap_err(),
            ResourcePathError::Empty
        );
    }
}
