//! Canonical workspace boundary enforcement (tech spec §14.2, design D4).
//!
//! Every provider-originated path is untrusted (`WISP-TS-WS-001`). The
//! eight-step rule:
//!
//! 1. reject absolute input;
//! 2. reject empty or invalid platform prefixes;
//! 3. normalise separators;
//! 4. reject traversal components;
//! 5. resolve against the canonical workspace root;
//! 6. detect symlink or junction escape;
//! 7. verify the final target remains within the workspace;
//! 8. revalidate immediately before mutation.
//!
//! Steps 1–4 are enforced syntactically by [`ResourcePath::parse`]; this
//! module implements steps 5–7 (and is re-run by the gateway for step 8).
//! String-prefix comparison alone is never used: both sides of the
//! containment check are canonicalised paths compared component-wise.

use std::path::{Component, Path, PathBuf};

use wisp_domain::resource::ResourcePathError;
use wisp_domain::ResourcePath;

#[derive(Debug, thiserror::Error)]
pub enum PathPolicyError {
    #[error("invalid path: {0}")]
    Syntactic(#[from] ResourcePathError),
    #[error("the workspace root is not accessible: {0}")]
    RootUnavailable(std::io::Error),
    #[error("the path escapes the workspace boundary")]
    OutsideWorkspace,
    #[error("the path could not be resolved: {0}")]
    Resolution(std::io::Error),
    #[error("the target is a symbolic link, which writes must not follow")]
    SymlinkTarget,
}

/// Boundary validator bound to one canonical workspace root.
#[derive(Debug, Clone)]
pub struct PathPolicy {
    canonical_root: PathBuf,
}

impl PathPolicy {
    /// Canonicalise the workspace root once at construction (step 5 anchor).
    pub fn new(root: &Path) -> Result<Self, PathPolicyError> {
        let canonical_root = root
            .canonicalize()
            .map_err(PathPolicyError::RootUnavailable)?;
        Ok(Self { canonical_root })
    }

    #[must_use]
    pub fn canonical_root(&self) -> &Path {
        &self.canonical_root
    }

    /// Validate untrusted string input syntactically (steps 1–4) and then
    /// resolve it inside the boundary (steps 5–7).
    pub fn resolve_untrusted(&self, input: &str) -> Result<PathBuf, PathPolicyError> {
        let path = ResourcePath::parse(input)?;
        self.resolve(&path)
    }

    /// Steps 5–7 for an already syntactically valid relative path.
    ///
    /// Works for both existing targets and to-be-created targets: the
    /// deepest *existing* ancestor of the candidate is canonicalised (which
    /// resolves any symlink or junction in the existing portion) and must
    /// stay inside the canonical root. If the final target itself exists it
    /// is fully canonicalised, catching a symlink target that points
    /// outside the workspace (`WISP-TS-WS-002`).
    pub fn resolve(&self, path: &ResourcePath) -> Result<PathBuf, PathPolicyError> {
        let mut candidate = self.canonical_root.clone();
        for component in path.components() {
            candidate.push(component);
        }
        // Defence in depth: the joined candidate must still be a clean
        // extension of the root before any filesystem access.
        if !is_clean_extension(&self.canonical_root, &candidate) {
            return Err(PathPolicyError::OutsideWorkspace);
        }

        // Split into deepest existing ancestor + non-existing suffix.
        let (existing, suffix) = split_existing(&candidate);
        let canonical_existing = existing
            .canonicalize()
            .map_err(PathPolicyError::Resolution)?;
        if !canonical_existing.starts_with(&self.canonical_root) {
            return Err(PathPolicyError::OutsideWorkspace);
        }
        let resolved = canonical_existing.join(&suffix);
        // The suffix contains no `..` (guaranteed by ResourcePath), so the
        // result cannot leave the verified ancestor.
        Ok(resolved)
    }

    /// Step 8: revalidation immediately before mutation. In addition to the
    /// boundary check, refuses to write *through or onto* a symbolic link —
    /// including one introduced after approval (`WISP-TS-SEC-008`).
    pub fn resolve_for_write(&self, path: &ResourcePath) -> Result<PathBuf, PathPolicyError> {
        if path.is_root() {
            return Err(PathPolicyError::OutsideWorkspace);
        }
        let resolved = self.resolve(path)?;
        match std::fs::symlink_metadata(&resolved) {
            Ok(meta) if meta.file_type().is_symlink() => Err(PathPolicyError::SymlinkTarget),
            _ => Ok(resolved),
        }
    }
}

/// True when `candidate` equals `root` or extends it purely with normal
/// components (component-wise, not string-prefix).
fn is_clean_extension(root: &Path, candidate: &Path) -> bool {
    let Ok(rest) = candidate.strip_prefix(root) else {
        return false;
    };
    rest.components()
        .all(|c| matches!(c, Component::Normal(_)))
}

/// Split a path into its deepest existing ancestor and the remaining
/// (not yet existing) suffix.
fn split_existing(candidate: &Path) -> (PathBuf, PathBuf) {
    let mut existing = candidate.to_path_buf();
    let mut suffix_components: Vec<std::ffi::OsString> = Vec::new();
    // symlink_metadata (not exists()) so a dangling symlink counts as
    // "existing" and gets canonicalised — and then rejected — rather than
    // silently treated as a fresh file.
    while std::fs::symlink_metadata(&existing).is_err() {
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                suffix_components.push(name.to_owned());
                existing = parent.to_path_buf();
            }
            _ => break,
        }
    }
    let mut suffix = PathBuf::new();
    for component in suffix_components.iter().rev() {
        suffix.push(component);
    }
    (existing, suffix)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace() -> (tempfile::TempDir, PathPolicy) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("docs/nested")).unwrap();
        std::fs::write(dir.path().join("docs/a.txt"), "hello").unwrap();
        let policy = PathPolicy::new(dir.path()).unwrap();
        (dir, policy)
    }

    #[test]
    fn resolves_existing_file() {
        let (_dir, policy) = workspace();
        let resolved = policy.resolve_untrusted("docs/a.txt").unwrap();
        assert!(resolved.ends_with("docs/a.txt"));
        assert!(resolved.starts_with(policy.canonical_root()));
    }

    #[test]
    fn resolves_not_yet_existing_target() {
        let (_dir, policy) = workspace();
        let resolved = policy.resolve_untrusted("docs/new/report.md").unwrap();
        assert!(resolved.starts_with(policy.canonical_root()));
    }

    #[test]
    fn rejects_absolute_paths() {
        let (_dir, policy) = workspace();
        assert!(matches!(
            policy.resolve_untrusted("/etc/passwd"),
            Err(PathPolicyError::Syntactic(_))
        ));
    }

    #[test]
    fn rejects_traversal() {
        let (_dir, policy) = workspace();
        for input in ["../x", "docs/../../x", "..", "docs/../.."] {
            assert!(
                matches!(
                    policy.resolve_untrusted(input),
                    Err(PathPolicyError::Syntactic(ResourcePathError::Traversal))
                ),
                "{input} must be rejected"
            );
        }
    }

    #[test]
    fn rejects_windows_drive_and_unc() {
        let (_dir, policy) = workspace();
        for input in ["C:\\evil", "C:evil.txt", "\\\\server\\share\\x", "//server/share"] {
            assert!(
                matches!(
                    policy.resolve_untrusted(input),
                    Err(PathPolicyError::Syntactic(_))
                ),
                "{input} must be rejected"
            );
        }
    }

    #[test]
    fn sibling_prefix_directory_is_not_confused() {
        // `<tmp>/ws` and `<tmp>/ws-evil`: a naive string-prefix check on
        // "<tmp>/ws" would accept "<tmp>/ws-evil/…".
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("ws");
        let evil = parent.path().join("ws-evil");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&evil).unwrap();
        std::fs::write(evil.join("secret.txt"), "secret").unwrap();
        let policy = PathPolicy::new(&root).unwrap();

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&evil, root.join("link")).unwrap();
            assert!(matches!(
                policy.resolve_untrusted("link/secret.txt"),
                Err(PathPolicyError::OutsideWorkspace)
            ));
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escape_is_rejected_for_existing_target() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("ws");
        std::fs::create_dir_all(&root).unwrap();
        let outside = parent.path().join("outside.txt");
        std::fs::write(&outside, "outside").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("inside.txt")).unwrap();
        let policy = PathPolicy::new(&root).unwrap();
        assert!(matches!(
            policy.resolve_untrusted("inside.txt"),
            Err(PathPolicyError::OutsideWorkspace)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escape_via_intermediate_directory_is_rejected() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("ws");
        let outside_dir = parent.path().join("elsewhere");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside_dir).unwrap();
        std::os::unix::fs::symlink(&outside_dir, root.join("dir")).unwrap();
        let policy = PathPolicy::new(&root).unwrap();
        // Even a target that does not exist yet must not resolve through an
        // escaping intermediate symlink.
        assert!(matches!(
            policy.resolve_untrusted("dir/new-file.txt"),
            Err(PathPolicyError::OutsideWorkspace)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_inside_workspace_is_allowed_for_read_but_not_write() {
        let (_dir, policy) = workspace();
        let root = policy.canonical_root().to_path_buf();
        std::os::unix::fs::symlink(root.join("docs/a.txt"), root.join("alias.txt")).unwrap();
        // Reading through an inside-pointing symlink is fine.
        assert!(policy.resolve_untrusted("alias.txt").is_ok());
        // Writing onto a symlink is refused (`WISP-TS-SEC-008`).
        let path = ResourcePath::parse("alias.txt").unwrap();
        assert!(matches!(
            policy.resolve_for_write(&path),
            Err(PathPolicyError::SymlinkTarget)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn dangling_symlink_cannot_be_written() {
        let (_dir, policy) = workspace();
        let root = policy.canonical_root().to_path_buf();
        std::os::unix::fs::symlink("/nonexistent/target", root.join("dangling.txt")).unwrap();
        let path = ResourcePath::parse("dangling.txt").unwrap();
        assert!(policy.resolve_for_write(&path).is_err());
    }

    #[test]
    fn root_itself_cannot_be_a_write_target() {
        let (_dir, policy) = workspace();
        assert!(policy.resolve_for_write(&ResourcePath::root()).is_err());
    }
}
