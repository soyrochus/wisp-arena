## ADDED Requirements

### Requirement: Explicit native workspace selection
The user SHALL select exactly one local directory through a native directory dialog. WISP SHALL display its name and path, SHALL NOT silently broaden the boundary, and SHALL NOT create or modify ordinary files or metadata merely by opening it (`WISP-FR-WS-001`–`004`, `WISP-TS-WS-003`).

#### Scenario: Open a readable workspace
- **WHEN** the user selects a readable local directory
- **THEN** it becomes the exact active workspace, its immediate resources appear, and no file is created or modified in that directory

### Requirement: Workspace lifecycle and recents
WISP SHALL allow closing, switching, refreshing, and reopening a bounded recent workspace. An unavailable recent or restored workspace SHALL be identified without preventing selection of another workspace. Switching during an active operation SHALL require completion, cancellation, or explicit abandonment (`WISP-FR-WS-005`–`012`).

#### Scenario: Restore a missing workspace
- **WHEN** the last active workspace no longer exists at startup
- **THEN** WISP explains its unavailability and remains usable for choosing another workspace

#### Scenario: Switch during an operation
- **WHEN** the user requests another workspace while an operation is active
- **THEN** WISP prevents the switch until the operation is completed, cancelled, or explicitly abandoned

### Requirement: Hierarchical lazy resource tree
WISP SHALL show workspace files and directories in a hierarchical expandable tree, load directories incrementally, use stable directory-first sorting, and hide configured transient or internal patterns by default with an advanced reveal option (`WISP-FR-RES-001`–`005`).

#### Scenario: Expand a large directory
- **WHEN** the user expands a directory in a large workspace
- **THEN** WISP loads that directory asynchronously without enumerating the full workspace before the UI remains usable

### Requirement: Resource filtering and refresh
The Resources panel SHALL filter visible names and workspace-relative paths case-insensitively and SHALL expose explicit refresh. External-change notifications SHALL update or invalidate relevant tree and preview state without requiring restart (`WISP-FR-RES-006`–`007`, `WISP-FR-WS-011`–`012`).

#### Scenario: Filter by partial path
- **WHEN** the user enters mixed-case text matching part of a workspace-relative path
- **THEN** matching resources remain visible regardless of case and nonmatching branches are omitted or collapsed

### Requirement: Safe supported preview
WISP SHALL preview bounded UTF-8 plain text, Markdown, JSON, YAML, TOML, XML, source text, and common raster images without executing contents. Preview SHALL show path, type, and size when known; unsupported, binary, oversized, or invalid content SHALL receive metadata plus a plain explanation of whether provider/tool processing is available (`WISP-FR-RES-009`–`014`).

#### Scenario: Preview supported text
- **WHEN** the user previews a bounded UTF-8 Markdown file
- **THEN** WISP shows safe content with its workspace-relative path, type, and known size

#### Scenario: Preview unsupported content
- **WHEN** the user previews a resource with an unsupported format
- **THEN** WISP shows safe metadata, says direct preview is unavailable, and states whether an active capability can process it

### Requirement: Explicit resource context
The user SHALL select one or more files and optionally a directory focus as message context, see selections near the composer, remove them before sending, and retain the exact submitted selection on the resulting user message. WISP SHALL distinguish selected resources from the rest of the visible workspace (`WISP-FR-CTX-001`–`006`, `WISP-SEC-DATA-001`).

#### Scenario: Attach and remove resources
- **WHEN** the user selects two files, removes one, and submits a message
- **THEN** only the remaining file is shown as submitted context and recorded on that message

### Requirement: Canonical workspace boundary enforcement
Every provider-originated resource path SHALL be treated as untrusted, normalized as workspace-relative, and rejected if absolute, prefixed, traversing, malformed, or escaping through a symlink or junction. Canonical containment SHALL be revalidated immediately before mutation (`WISP-TS-WS-001`–`002`, `WISP-TS-SEC-002`, `WISP-TS-SEC-008`).

#### Scenario: Reject traversal
- **WHEN** a provider supplies an absolute path or a path containing traversal outside the workspace
- **THEN** WISP rejects it and reads or writes no outside resource

#### Scenario: Reject symlink escape
- **WHEN** a resource path resolves through an in-workspace link to an outside target
- **THEN** canonical boundary validation rejects access

### Requirement: Resource-change safety
Missing selected resources SHALL remain visibly unavailable and removable. If a target changes after a proposed modification is generated, WISP SHALL warn and invalidate the stale action before applying it (`WISP-FR-ERR-008`–`009`).

#### Scenario: Proposed target changes
- **WHEN** a file's identity or content changes after a write proposal but before execution
- **THEN** WISP refuses the stale approval and requires a newly reviewed proposal

