//! Canonically confined workspace services.

use async_trait::async_trait;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;
use thiserror::Error;
use wisp_domain::{ContextDisclosure, ContextReference, ResourcePath, WriteProposal};

pub const DEFAULT_READ_LIMIT: u64 = 1_048_576;

#[derive(Clone, Debug, Error)]
pub enum WorkspaceError {
    #[error("workspace is not a readable directory")]
    InvalidRoot,
    #[error("resource is outside the active workspace")]
    OutsideWorkspace,
    #[error("resource does not exist")]
    Missing,
    #[error("resource is too large")]
    TooLarge,
    #[error("operation was cancelled")]
    Cancelled,
    #[error("resource changed after review")]
    StaleTarget,
    #[error("proposed content does not match its digest")]
    ProposalChanged,
    #[error("workspace operation failed: {0}")]
    Io(String),
}

impl From<std::io::Error> for WorkspaceError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value.kind().to_string())
    }
}

#[derive(Clone, Debug)]
pub struct CancellationToken(Arc<AtomicBool>);
impl CancellationToken {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    fn check(&self) -> Result<(), WorkspaceError> {
        if self.0.load(Ordering::Acquire) {
            Err(WorkspaceError::Cancelled)
        } else {
            Ok(())
        }
    }
}
impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct Workspace {
    root: PathBuf,
}
impl Workspace {
    /// Opens the exact directory without creating any workspace metadata.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, WorkspaceError> {
        let metadata = fs::metadata(path.as_ref()).map_err(|_| WorkspaceError::InvalidRoot)?;
        if !metadata.is_dir() {
            return Err(WorkspaceError::InvalidRoot);
        }
        let root = fs::canonicalize(path.as_ref()).map_err(|_| WorkspaceError::InvalidRoot)?;
        Ok(Self { root })
    }
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn resolve_existing(&self, resource: &ResourcePath) -> Result<PathBuf, WorkspaceError> {
        let candidate = self.root.join(resource.as_path());
        let canonical = fs::canonicalize(candidate).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                WorkspaceError::Missing
            } else {
                error.into()
            }
        })?;
        if !canonical.starts_with(&self.root) {
            return Err(WorkspaceError::OutsideWorkspace);
        }
        Ok(canonical)
    }

    pub fn resolve_write_target(&self, resource: &ResourcePath) -> Result<PathBuf, WorkspaceError> {
        let candidate = self.root.join(resource.as_path());
        let parent = candidate.parent().ok_or(WorkspaceError::OutsideWorkspace)?;
        let canonical_parent = fs::canonicalize(parent).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                WorkspaceError::Missing
            } else {
                error.into()
            }
        })?;
        if !canonical_parent.starts_with(&self.root) {
            return Err(WorkspaceError::OutsideWorkspace);
        }
        if candidate.exists() {
            let canonical_target = fs::canonicalize(&candidate)?;
            if !canonical_target.starts_with(&self.root) {
                return Err(WorkspaceError::OutsideWorkspace);
            }
        }
        Ok(candidate)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResourceEntry {
    pub path: ResourcePath,
    pub name: String,
    pub is_directory: bool,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Preview {
    Text {
        path: ResourcePath,
        media_type: String,
        size: u64,
        content: String,
    },
    RasterImage {
        path: ResourcePath,
        media_type: String,
        size: u64,
        bytes: Vec<u8>,
    },
    MetadataOnly {
        path: ResourcePath,
        size: u64,
        reason: String,
        provider_processing_available: bool,
    },
}

#[async_trait]
pub trait WorkspaceGateway: Send + Sync {
    async fn list(
        &self,
        directory: Option<ResourcePath>,
        filter: Option<String>,
        cancellation: CancellationToken,
    ) -> Result<Vec<ResourceEntry>, WorkspaceError>;
    async fn read_text(
        &self,
        path: ResourcePath,
        limit: u64,
        cancellation: CancellationToken,
    ) -> Result<String, WorkspaceError>;
    async fn preview(
        &self,
        path: ResourcePath,
        limit: u64,
        cancellation: CancellationToken,
    ) -> Result<Preview, WorkspaceError>;
    async fn search(
        &self,
        query: String,
        max_results: usize,
        cancellation: CancellationToken,
    ) -> Result<Vec<ResourcePath>, WorkspaceError>;
    async fn apply_write(
        &self,
        proposal: WriteProposal,
        cancellation: CancellationToken,
    ) -> Result<(), WorkspaceError>;
}

#[derive(Clone, Debug)]
pub struct LocalWorkspaceGateway {
    workspace: Workspace,
    hidden_names: BTreeSet<String>,
}
impl LocalWorkspaceGateway {
    pub fn new(workspace: Workspace, hidden_names: impl IntoIterator<Item = String>) -> Self {
        Self {
            workspace,
            hidden_names: hidden_names.into_iter().collect(),
        }
    }
    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }
}

#[async_trait]
impl WorkspaceGateway for LocalWorkspaceGateway {
    async fn list(
        &self,
        directory: Option<ResourcePath>,
        filter: Option<String>,
        cancellation: CancellationToken,
    ) -> Result<Vec<ResourceEntry>, WorkspaceError> {
        cancellation.check()?;
        let workspace = self.workspace.clone();
        let hidden = self.hidden_names.clone();
        tokio::task::spawn_blocking(move || {
            cancellation.check()?;
            let absolute = match &directory {
                Some(path) => workspace.resolve_existing(path)?,
                None => workspace.root.clone(),
            };
            let mut entries = Vec::new();
            for entry in fs::read_dir(absolute)? {
                cancellation.check()?;
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if hidden.contains(&name) {
                    continue;
                }
                let entry_path = entry.path();
                let relative = entry_path
                    .strip_prefix(&workspace.root)
                    .map_err(|_| WorkspaceError::OutsideWorkspace)?;
                let path = ResourcePath::parse(relative.to_string_lossy().replace('\\', "/"))
                    .map_err(|_| WorkspaceError::OutsideWorkspace)?;
                if filter.as_ref().is_some_and(|needle| {
                    !path
                        .as_str()
                        .to_lowercase()
                        .contains(&needle.to_lowercase())
                }) {
                    continue;
                }
                let metadata = entry.metadata()?;
                entries.push(ResourceEntry {
                    path,
                    name,
                    is_directory: metadata.is_dir(),
                    size: metadata.is_file().then_some(metadata.len()),
                });
            }
            entries.sort_by(|left, right| {
                (!left.is_directory, left.name.to_lowercase())
                    .cmp(&(!right.is_directory, right.name.to_lowercase()))
            });
            Ok(entries)
        })
        .await
        .map_err(|_| WorkspaceError::Io("workspace worker stopped".into()))?
    }

    async fn read_text(
        &self,
        path: ResourcePath,
        limit: u64,
        cancellation: CancellationToken,
    ) -> Result<String, WorkspaceError> {
        cancellation.check()?;
        let workspace = self.workspace.clone();
        tokio::task::spawn_blocking(move || {
            read_bounded_text(&workspace.resolve_existing(&path)?, limit, &cancellation)
        })
        .await
        .map_err(|_| WorkspaceError::Io("workspace worker stopped".into()))?
    }

    async fn preview(
        &self,
        path: ResourcePath,
        limit: u64,
        cancellation: CancellationToken,
    ) -> Result<Preview, WorkspaceError> {
        cancellation.check()?;
        let workspace = self.workspace.clone();
        tokio::task::spawn_blocking(move || preview_sync(&workspace, path, limit, &cancellation))
            .await
            .map_err(|_| WorkspaceError::Io("workspace worker stopped".into()))?
    }

    async fn search(
        &self,
        query: String,
        max_results: usize,
        cancellation: CancellationToken,
    ) -> Result<Vec<ResourcePath>, WorkspaceError> {
        cancellation.check()?;
        let workspace = self.workspace.clone();
        let hidden = self.hidden_names.clone();
        tokio::task::spawn_blocking(move || {
            let query = query.to_lowercase();
            let mut pending = vec![workspace.root.clone()];
            let mut matches = Vec::new();
            while let Some(directory) = pending.pop() {
                cancellation.check()?;
                for entry in fs::read_dir(directory)? {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if hidden.contains(&name) {
                        continue;
                    }
                    let entry_path = entry.path();
                    let relative = entry_path
                        .strip_prefix(&workspace.root)
                        .map_err(|_| WorkspaceError::OutsideWorkspace)?;
                    let path = ResourcePath::parse(relative.to_string_lossy().replace('\\', "/"))
                        .map_err(|_| WorkspaceError::OutsideWorkspace)?;
                    if path.as_str().to_lowercase().contains(&query) {
                        matches.push(path.clone());
                        if matches.len() >= max_results {
                            return Ok(matches);
                        }
                    }
                    let file_type = entry.file_type()?;
                    if file_type.is_dir() && !file_type.is_symlink() {
                        pending.push(entry_path);
                    }
                }
            }
            Ok(matches)
        })
        .await
        .map_err(|_| WorkspaceError::Io("workspace worker stopped".into()))?
    }

    async fn apply_write(
        &self,
        proposal: WriteProposal,
        cancellation: CancellationToken,
    ) -> Result<(), WorkspaceError> {
        cancellation.check()?;
        let workspace = self.workspace.clone();
        tokio::task::spawn_blocking(move || {
            PlatformAtomicWriter.apply(&workspace, &proposal, &cancellation)
        })
        .await
        .map_err(|_| WorkspaceError::Io("workspace worker stopped".into()))?
    }
}

fn read_bounded_text(
    path: &Path,
    limit: u64,
    cancellation: &CancellationToken,
) -> Result<String, WorkspaceError> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(WorkspaceError::Missing);
    }
    if metadata.len() > limit {
        return Err(WorkspaceError::TooLarge);
    }
    let file = File::open(path)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(limit + 1).read_to_end(&mut bytes)?;
    cancellation.check()?;
    if bytes.len() as u64 > limit {
        return Err(WorkspaceError::TooLarge);
    }
    String::from_utf8(bytes).map_err(|_| WorkspaceError::Io("resource is not UTF-8 text".into()))
}

fn preview_sync(
    workspace: &Workspace,
    path: ResourcePath,
    limit: u64,
    cancellation: &CancellationToken,
) -> Result<Preview, WorkspaceError> {
    let absolute = workspace.resolve_existing(&path)?;
    let metadata = fs::metadata(&absolute)?;
    let size = metadata.len();
    if !metadata.is_file() {
        return Ok(Preview::MetadataOnly {
            path,
            size,
            reason: "Directory preview is unavailable".into(),
            provider_processing_available: false,
        });
    }
    if size > limit {
        return Ok(Preview::MetadataOnly {
            path,
            size,
            reason: "Resource exceeds the safe preview limit".into(),
            provider_processing_available: true,
        });
    }
    let extension = absolute
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let image_type = match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    };
    let mut bytes = Vec::with_capacity(size as usize);
    File::open(&absolute)?.read_to_end(&mut bytes)?;
    cancellation.check()?;
    if let Some(media_type) = image_type {
        return Ok(Preview::RasterImage {
            path,
            media_type: media_type.into(),
            size,
            bytes,
        });
    }
    if bytes.contains(&0) {
        return Ok(Preview::MetadataOnly {
            path,
            size,
            reason: "Binary preview is unavailable".into(),
            provider_processing_available: false,
        });
    }
    match String::from_utf8(bytes) {
        Ok(content) => Ok(Preview::Text {
            path,
            media_type: media_type_for_extension(&extension).into(),
            size,
            content,
        }),
        Err(_) => Ok(Preview::MetadataOnly {
            path,
            size,
            reason: "Text encoding is unsupported".into(),
            provider_processing_available: false,
        }),
    }
}

fn media_type_for_extension(extension: &str) -> &'static str {
    match extension {
        "md" => "text/markdown",
        "json" => "application/json",
        "yaml" | "yml" => "application/yaml",
        "toml" => "application/toml",
        "xml" => "application/xml",
        _ => "text/plain",
    }
}

pub trait AtomicWriter: Send + Sync {
    fn apply(
        &self,
        workspace: &Workspace,
        proposal: &WriteProposal,
        cancellation: &CancellationToken,
    ) -> Result<(), WorkspaceError>;
}

#[derive(Clone, Copy, Debug)]
pub struct PlatformAtomicWriter;
impl AtomicWriter for PlatformAtomicWriter {
    fn apply(
        &self,
        workspace: &Workspace,
        proposal: &WriteProposal,
        cancellation: &CancellationToken,
    ) -> Result<(), WorkspaceError> {
        cancellation.check()?;
        let content_digest = hex_digest(proposal.content.as_bytes());
        if content_digest != proposal.content_digest {
            return Err(WorkspaceError::ProposalChanged);
        }
        let target = workspace.resolve_write_target(&proposal.target)?;
        if let Some(expected) = &proposal.base_digest {
            if !target.exists() || file_digest(&target)? != *expected {
                return Err(WorkspaceError::StaleTarget);
            }
        } else if target.exists() {
            return Err(WorkspaceError::StaleTarget);
        }
        // Revalidate after target identity and immediately before mutation.
        let target = workspace.resolve_write_target(&proposal.target)?;
        cancellation.check()?;
        let parent = target.parent().ok_or(WorkspaceError::OutsideWorkspace)?;
        let mut temporary = NamedTempFile::new_in(parent)?;
        temporary.write_all(proposal.content.as_bytes())?;
        temporary.as_file_mut().flush()?;
        temporary.as_file().sync_all()?;
        temporary
            .persist(&target)
            .map_err(|error| WorkspaceError::Io(error.error.kind().to_string()))?;
        if let Ok(directory) = OpenOptions::new().read(true).open(parent) {
            let _ = directory.sync_all();
        }
        Ok(())
    }
}

pub fn hex_digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn file_digest(path: &Path) -> Result<String, WorkspaceError> {
    let mut bytes = Vec::new();
    File::open(path)?.read_to_end(&mut bytes)?;
    Ok(hex_digest(&bytes))
}

#[derive(Clone, Debug, Default)]
pub struct ContextSelection {
    files: Vec<ResourcePath>,
    directory_focus: Option<ResourcePath>,
}
impl ContextSelection {
    pub fn add_file(&mut self, path: ResourcePath) {
        if !self.files.contains(&path) {
            self.files.push(path);
        }
    }
    pub fn remove(&mut self, path: &ResourcePath) {
        self.files.retain(|candidate| candidate != path);
        if self.directory_focus.as_ref() == Some(path) {
            self.directory_focus = None;
        }
    }
    pub fn set_directory_focus(&mut self, path: Option<ResourcePath>) {
        self.directory_focus = path;
    }
    pub fn snapshot(&self, workspace: &Workspace) -> Vec<ContextReference> {
        let mut result: Vec<_> = self
            .files
            .iter()
            .cloned()
            .map(|path| ContextReference {
                available: workspace.resolve_existing(&path).is_ok(),
                path,
                is_directory_focus: false,
                disclosure: ContextDisclosure::Selected,
            })
            .collect();
        if let Some(path) = self.directory_focus.clone() {
            result.push(ContextReference {
                available: workspace.resolve_existing(&path).is_ok(),
                path,
                is_directory_focus: true,
                disclosure: ContextDisclosure::Selected,
            });
        }
        result
    }
}

#[derive(Debug)]
pub struct DebouncedInvalidation {
    delay: Duration,
    last_signal: Option<Instant>,
}

pub struct WorkspaceWatcher {
    _watcher: RecommendedWatcher,
    changes: std::sync::mpsc::Receiver<notify::Result<notify::Event>>,
    debounce: DebouncedInvalidation,
}

impl WorkspaceWatcher {
    pub fn start(workspace: &Workspace, delay: Duration) -> Result<Self, WorkspaceError> {
        let (sender, changes) = std::sync::mpsc::channel();
        let mut watcher = notify::recommended_watcher(move |event| {
            let _ = sender.send(event);
        })
        .map_err(|_| WorkspaceError::Io("workspace watcher unavailable".into()))?;
        watcher
            .watch(workspace.root(), RecursiveMode::Recursive)
            .map_err(|_| WorkspaceError::Io("workspace watcher unavailable".into()))?;
        Ok(Self {
            _watcher: watcher,
            changes,
            debounce: DebouncedInvalidation::new(delay),
        })
    }

    /// Returns true once a burst of best-effort notifications has settled.
    pub fn poll_invalidated(&mut self) -> bool {
        while let Ok(event) = self.changes.try_recv() {
            if event.is_ok() {
                self.debounce.signal();
            }
        }
        self.debounce.take_ready()
    }
}
impl DebouncedInvalidation {
    pub fn new(delay: Duration) -> Self {
        Self {
            delay,
            last_signal: None,
        }
    }
    pub fn signal(&mut self) {
        self.last_signal = Some(Instant::now());
    }
    pub fn take_ready(&mut self) -> bool {
        if self
            .last_signal
            .is_some_and(|at| at.elapsed() >= self.delay)
        {
            self.last_signal = None;
            true
        } else {
            false
        }
    }
}
