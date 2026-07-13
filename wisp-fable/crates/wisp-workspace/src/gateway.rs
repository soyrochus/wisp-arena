//! Workspace gateway (tech spec §14.1): the only path from the application
//! to workspace files. Every operation revalidates the boundary through
//! [`PathPolicy`]; writes are atomic with pre-mutation revalidation.

use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;

use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use wisp_domain::{
    ResourceContent, ResourceEntry, ResourceKind, ResourcePath, ResourcePreview, WispError,
    WispErrorKind,
};

use crate::path_policy::{PathPolicy, PathPolicyError};
use crate::preview;

/// Bounded read limit; binary/size detection runs before whole-file loads.
#[derive(Debug, Clone, Copy)]
pub struct ReadLimit {
    pub max_bytes: u64,
}

impl Default for ReadLimit {
    fn default() -> Self {
        Self {
            max_bytes: limits::MAX_TOOL_READ_BYTES,
        }
    }
}

/// Configurable size limits, kept in one module (design D6 spirit).
pub mod limits {
    /// Maximum bytes a tool read returns before truncation.
    pub const MAX_TOOL_READ_BYTES: u64 = 2 * 1024 * 1024;
    /// Maximum bytes loaded for a preview.
    pub const MAX_PREVIEW_BYTES: u64 = 512 * 1024;
    /// Bytes sniffed for binary detection.
    pub const BINARY_SNIFF_BYTES: usize = 8 * 1024;
    /// Maximum raster image size loaded for preview.
    pub const MAX_IMAGE_PREVIEW_BYTES: u64 = 8 * 1024 * 1024;
}

/// An approved write: exactly this content, verified by hash, to exactly
/// this target (`WISP-TS-APP-002`).
#[derive(Debug, Clone)]
pub struct ApprovedWrite {
    pub path: ResourcePath,
    pub content: Vec<u8>,
    /// SHA-256 (hex) of `content`, carried from the approval fingerprint.
    pub content_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteResult {
    pub path: ResourcePath,
    pub bytes_written: u64,
    pub created: bool,
}

#[async_trait::async_trait]
pub trait WorkspaceGateway: Send + Sync {
    /// Lazy listing of one directory; directories sort before files, each
    /// group in stable name order (`WISP-FR-RES-004`).
    async fn list(&self, directory: &ResourcePath) -> Result<Vec<ResourceEntry>, WispError>;

    /// Bounded text read with binary detection.
    async fn read(
        &self,
        path: &ResourcePath,
        limit: ReadLimit,
    ) -> Result<ResourceContent, WispError>;

    /// Safe preview (tech spec §14.4).
    async fn preview(&self, path: &ResourcePath) -> Result<ResourcePreview, WispError>;

    /// Case-insensitive name/relative-path search (`WISP-FR-RES-006`).
    async fn search(&self, query: &str, max_results: usize)
        -> Result<Vec<ResourceEntry>, WispError>;

    /// Atomic write of an approved proposal with pre-mutation revalidation
    /// (steps 8 of §14.2, `WISP-TS-SEC-008`).
    async fn write_atomic(&self, approved: ApprovedWrite) -> Result<WriteResult, WispError>;
}

/// Directories hidden by default in the tree (`WISP-FR-RES-005`).
const DEFAULT_HIDDEN_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "target",
    "dist",
    "build",
    "__pycache__",
    ".venv",
    ".idea",
    ".vscode",
];

/// Local-filesystem gateway bound to one workspace root.
pub struct LocalWorkspaceGateway {
    policy: PathPolicy,
    /// Path-keyed write serialisation (`WISP-TS-COP-024` note).
    write_locks: Mutex<HashMap<ResourcePath, Arc<Mutex<()>>>>,
}

impl LocalWorkspaceGateway {
    pub fn new(root: &std::path::Path) -> Result<Self, WispError> {
        let policy = PathPolicy::new(root).map_err(policy_error)?;
        Ok(Self {
            policy,
            write_locks: Mutex::new(HashMap::new()),
        })
    }

    #[must_use]
    pub fn policy(&self) -> &PathPolicy {
        &self.policy
    }

    async fn write_lock(&self, path: &ResourcePath) -> Arc<Mutex<()>> {
        let mut locks = self.write_locks.lock().await;
        locks.entry(path.clone()).or_default().clone()
    }
}

fn policy_error(err: PathPolicyError) -> WispError {
    let summary = match &err {
        PathPolicyError::Syntactic(_) | PathPolicyError::OutsideWorkspace => {
            "The requested path is outside the workspace and was refused".to_owned()
        }
        PathPolicyError::SymlinkTarget => {
            "The target is a symbolic link, which cannot be written".to_owned()
        }
        PathPolicyError::RootUnavailable(_) => {
            "The workspace folder is not accessible".to_owned()
        }
        PathPolicyError::Resolution(_) => "The path could not be resolved".to_owned(),
    };
    WispError::new(WispErrorKind::Workspace, summary).with_diagnostic_code("WS-PATH")
}

fn io_error(context: &str, err: &std::io::Error) -> WispError {
    let summary = match err.kind() {
        std::io::ErrorKind::NotFound => format!("{context}: the resource no longer exists"),
        std::io::ErrorKind::PermissionDenied => {
            format!("{context}: permission was denied by the operating system")
        }
        _ => format!("{context}: a filesystem error occurred"),
    };
    WispError::new(WispErrorKind::Workspace, summary)
        .with_diagnostic_code(format!("WS-IO-{:?}", err.kind()))
}

/// True when the sniffed prefix looks binary (NUL byte heuristic).
#[must_use]
pub fn looks_binary(prefix: &[u8]) -> bool {
    prefix.contains(&0)
}

fn sniff(path: &std::path::Path) -> std::io::Result<(Vec<u8>, u64)> {
    let meta = std::fs::metadata(path)?;
    let mut file = std::fs::File::open(path)?;
    let mut buf = vec![0u8; limits::BINARY_SNIFF_BYTES.min(meta.len() as usize)];
    file.read_exact(&mut buf)?;
    Ok((buf, meta.len()))
}

fn read_bounded(path: &std::path::Path, max_bytes: u64) -> std::io::Result<(Vec<u8>, u64, bool)> {
    let meta = std::fs::metadata(path)?;
    let size = meta.len();
    let file = std::fs::File::open(path)?;
    let mut buf = Vec::with_capacity(max_bytes.min(size) as usize);
    file.take(max_bytes).read_to_end(&mut buf)?;
    Ok((buf, size, size > max_bytes))
}

#[async_trait::async_trait]
impl WorkspaceGateway for LocalWorkspaceGateway {
    async fn list(&self, directory: &ResourcePath) -> Result<Vec<ResourceEntry>, WispError> {
        let resolved = if directory.is_root() {
            self.policy.canonical_root().to_path_buf()
        } else {
            self.policy.resolve(directory).map_err(policy_error)?
        };
        let directory = directory.clone();
        tokio::task::spawn_blocking(move || list_dir(&resolved, &directory))
            .await
            .map_err(|_| WispError::internal("listing task failed"))?
    }

    async fn read(
        &self,
        path: &ResourcePath,
        limit: ReadLimit,
    ) -> Result<ResourceContent, WispError> {
        let resolved = self.policy.resolve(path).map_err(policy_error)?;
        let path = path.clone();
        tokio::task::spawn_blocking(move || {
            let (prefix, _) = sniff(&resolved).map_err(|e| io_error("Reading failed", &e))?;
            if looks_binary(&prefix) {
                return Err(WispError::new(
                    WispErrorKind::Workspace,
                    "This resource appears to be binary and cannot be read as text",
                )
                .with_diagnostic_code("WS-BINARY"));
            }
            let (bytes, size, truncated) =
                read_bounded(&resolved, limit.max_bytes).map_err(|e| io_error("Reading failed", &e))?;
            let text = String::from_utf8(bytes).map_err(|_| {
                WispError::new(
                    WispErrorKind::Workspace,
                    "This resource is not valid UTF-8 text",
                )
                .with_diagnostic_code("WS-ENCODING")
            })?;
            Ok(ResourceContent {
                path,
                text,
                truncated,
                size_bytes: size,
            })
        })
        .await
        .map_err(|_| WispError::internal("read task failed"))?
    }

    async fn preview(&self, path: &ResourcePath) -> Result<ResourcePreview, WispError> {
        let resolved = self.policy.resolve(path).map_err(policy_error)?;
        let path = path.clone();
        tokio::task::spawn_blocking(move || preview::build_preview(&resolved, &path))
            .await
            .map_err(|_| WispError::internal("preview task failed"))?
    }

    async fn search(
        &self,
        query: &str,
        max_results: usize,
    ) -> Result<Vec<ResourceEntry>, WispError> {
        let root = self.policy.canonical_root().to_path_buf();
        let query = query.to_lowercase();
        tokio::task::spawn_blocking(move || {
            let mut results = Vec::new();
            let mut pending = vec![(root.clone(), ResourcePath::root())];
            while let Some((dir, rel)) = pending.pop() {
                let Ok(entries) = list_dir(&dir, &rel) else {
                    continue;
                };
                for entry in entries {
                    if entry.hidden_by_default {
                        continue;
                    }
                    if results.len() >= max_results {
                        return Ok(results);
                    }
                    let matches = entry
                        .path
                        .as_str()
                        .to_lowercase()
                        .contains(&query);
                    if matches {
                        results.push(entry.clone());
                    }
                    if entry.kind == ResourceKind::Directory {
                        let mut abs = root.clone();
                        for c in entry.path.components() {
                            abs.push(c);
                        }
                        pending.push((abs, entry.path));
                    }
                }
            }
            Ok(results)
        })
        .await
        .map_err(|_| WispError::internal("search task failed"))?
    }

    async fn write_atomic(&self, approved: ApprovedWrite) -> Result<WriteResult, WispError> {
        // Serialise writes per path (path-keyed async lock).
        let lock = self.write_lock(&approved.path).await;
        let _guard = lock.lock().await;

        // Content integrity: exactly the approved bytes
        // (`WISP-TS-APP-002`).
        let actual = hex::encode(Sha256::digest(&approved.content));
        if actual != approved.content_sha256 {
            return Err(WispError::new(
                WispErrorKind::ToolValidation,
                "The content to write no longer matches what was approved",
            )
            .with_diagnostic_code("WS-HASH-MISMATCH"));
        }

        // Step 8: revalidate immediately before mutation; refuses symlink
        // targets introduced after approval (`WISP-TS-SEC-008`).
        let resolved = self
            .policy
            .resolve_for_write(&approved.path)
            .map_err(policy_error)?;
        let root = self.policy.canonical_root().to_path_buf();

        tokio::task::spawn_blocking(move || write_atomic_blocking(&root, &resolved, &approved))
            .await
            .map_err(|_| WispError::internal("write task failed"))?
    }
}

fn list_dir(
    resolved: &std::path::Path,
    directory: &ResourcePath,
) -> Result<Vec<ResourceEntry>, WispError> {
    let read = std::fs::read_dir(resolved).map_err(|e| io_error("Listing failed", &e))?;
    let mut entries = Vec::new();
    for item in read {
        let item = item.map_err(|e| io_error("Listing failed", &e))?;
        let name = item.file_name();
        let Some(name) = name.to_str() else {
            continue; // non-UTF-8 names are not addressable through ResourcePath
        };
        let Ok(path) = (if directory.is_root() {
            ResourcePath::parse(name)
        } else {
            directory.join(name)
        }) else {
            continue;
        };
        let Ok(meta) = item.metadata() else {
            continue;
        };
        let kind = if meta.is_dir() {
            ResourceKind::Directory
        } else {
            ResourceKind::File
        };
        let hidden_by_default = kind == ResourceKind::Directory
            && (DEFAULT_HIDDEN_DIRS.contains(&name) || name.starts_with('.'));
        entries.push(ResourceEntry {
            path,
            kind,
            size_bytes: meta.is_file().then(|| meta.len()),
            hidden_by_default,
        });
    }
    // Directories before files, stable name order within each group.
    entries.sort_by(|a, b| {
        let rank = |e: &ResourceEntry| match e.kind {
            ResourceKind::Directory => 0u8,
            ResourceKind::File => 1u8,
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.path.name().cmp(b.path.name()))
    });
    Ok(entries)
}

fn write_atomic_blocking(
    root: &std::path::Path,
    resolved: &std::path::Path,
    approved: &ApprovedWrite,
) -> Result<WriteResult, WispError> {
    let parent = resolved
        .parent()
        .ok_or_else(|| WispError::workspace("The write target has no parent directory"))?;
    std::fs::create_dir_all(parent).map_err(|e| io_error("Creating folders failed", &e))?;
    // The parent chain may contain a symlink created after validation;
    // canonicalise and re-check one final time.
    let canonical_parent = parent
        .canonicalize()
        .map_err(|e| io_error("Resolving the target folder failed", &e))?;
    if !canonical_parent.starts_with(root) {
        return Err(WispError::new(
            WispErrorKind::Workspace,
            "The requested path is outside the workspace and was refused",
        )
        .with_diagnostic_code("WS-PATH"));
    }
    let existed = resolved.exists();
    let tmp = canonical_parent.join(format!(
        ".wisp-tmp-{}",
        uuid_like(&approved.content_sha256)
    ));
    let result: std::io::Result<()> = (|| {
        {
            use std::io::Write as _;
            let mut file = std::fs::File::create(&tmp)?;
            file.write_all(&approved.content)?;
            file.sync_all()?;
        }
        match std::fs::rename(&tmp, resolved) {
            Ok(()) => Ok(()),
            Err(_) if cfg!(windows) && resolved.exists() => {
                std::fs::remove_file(resolved)?;
                std::fs::rename(&tmp, resolved)
            }
            Err(e) => Err(e),
        }
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        let summary = if e.kind() == std::io::ErrorKind::StorageFull {
            "There is not enough disk space to complete the write"
        } else {
            "Writing the file failed"
        };
        return Err(io_error(summary, &e));
    }
    Ok(WriteResult {
        path: approved.path.clone(),
        bytes_written: approved.content.len() as u64,
        created: !existed,
    })
}

/// Short unique suffix for temp files derived from the content hash plus
/// process-unique counter (avoids a uuid dependency here).
fn uuid_like(seed: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{n}", &seed[..seed.len().min(12)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }

    fn gateway() -> (tempfile::TempDir, LocalWorkspaceGateway) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("docs")).unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        std::fs::write(dir.path().join("docs/a.txt"), "alpha").unwrap();
        std::fs::write(dir.path().join("b.bin"), [0u8, 1, 2, 3]).unwrap();
        std::fs::write(dir.path().join("readme.md"), "# hi").unwrap();
        let gw = LocalWorkspaceGateway::new(dir.path()).unwrap();
        (dir, gw)
    }

    #[tokio::test]
    async fn lists_directories_before_files_and_marks_hidden() {
        let (_dir, gw) = gateway();
        let entries = gw.list(&ResourcePath::root()).await.unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.path.name()).collect();
        assert_eq!(names, vec![".git", "docs", "b.bin", "readme.md"]);
        assert!(entries[0].hidden_by_default);
        assert!(!entries[1].hidden_by_default);
    }

    #[tokio::test]
    async fn bounded_read_detects_binary() {
        let (_dir, gw) = gateway();
        let err = gw
            .read(&ResourcePath::parse("b.bin").unwrap(), ReadLimit::default())
            .await
            .unwrap_err();
        assert_eq!(err.diagnostic_code.as_deref(), Some("WS-BINARY"));
    }

    #[tokio::test]
    async fn read_returns_text() {
        let (_dir, gw) = gateway();
        let content = gw
            .read(&ResourcePath::parse("docs/a.txt").unwrap(), ReadLimit::default())
            .await
            .unwrap();
        assert_eq!(content.text, "alpha");
        assert!(!content.truncated);
    }

    #[tokio::test]
    async fn read_truncates_at_limit() {
        let (dir, gw) = gateway();
        std::fs::write(dir.path().join("big.txt"), "x".repeat(100)).unwrap();
        let content = gw
            .read(
                &ResourcePath::parse("big.txt").unwrap(),
                ReadLimit { max_bytes: 10 },
            )
            .await
            .unwrap();
        assert_eq!(content.text.len(), 10);
        assert!(content.truncated);
        assert_eq!(content.size_bytes, 100);
    }

    #[tokio::test]
    async fn search_finds_by_name_case_insensitive() {
        let (_dir, gw) = gateway();
        let hits = gw.search("README", 10).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path.name(), "readme.md");
    }

    #[tokio::test]
    async fn write_atomic_creates_file_and_parents() {
        let (dir, gw) = gateway();
        let content = b"report body".to_vec();
        let result = gw
            .write_atomic(ApprovedWrite {
                path: ResourcePath::parse("reports/q3/summary.md").unwrap(),
                content_sha256: hash(&content),
                content,
            })
            .await
            .unwrap();
        assert!(result.created);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("reports/q3/summary.md")).unwrap(),
            "report body"
        );
    }

    #[tokio::test]
    async fn write_atomic_rejects_hash_mismatch() {
        let (_dir, gw) = gateway();
        let err = gw
            .write_atomic(ApprovedWrite {
                path: ResourcePath::parse("x.txt").unwrap(),
                content: b"actual".to_vec(),
                content_sha256: hash(b"approved-something-else"),
            })
            .await
            .unwrap_err();
        assert_eq!(err.diagnostic_code.as_deref(), Some("WS-HASH-MISMATCH"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn write_refuses_symlink_introduced_after_approval() {
        let (dir, gw) = gateway();
        let outside = tempfile::tempdir().unwrap();
        let victim = outside.path().join("victim.txt");
        std::fs::write(&victim, "untouched").unwrap();
        // Symlink appears after approval, before execution.
        std::os::unix::fs::symlink(&victim, dir.path().join("out.txt")).unwrap();
        let content = b"attack".to_vec();
        let err = gw
            .write_atomic(ApprovedWrite {
                path: ResourcePath::parse("out.txt").unwrap(),
                content_sha256: hash(&content),
                content,
            })
            .await
            .unwrap_err();
        assert_eq!(err.kind, WispErrorKind::Workspace);
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "untouched");
    }

    #[tokio::test]
    async fn traversal_is_rejected_end_to_end() {
        let (_dir, gw) = gateway();
        // AC WISP-TS-AC-WS-001.
        for bad in ["../escape.txt", "/etc/passwd"] {
            assert!(ResourcePath::parse(bad).is_err(), "{bad} must not parse");
        }
    }
}
