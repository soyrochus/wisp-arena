# resource-browser

Resource tree, filtering, preview, and explicit context selection. Covers `WISP-FR-RES-*`, `WISP-FR-CTX-*`, and tech spec §14.3/§14.4.

## ADDED Requirements

### Requirement: Hierarchical resource tree
WISP SHALL display workspace files and directories as a hierarchical tree with expand/collapse, lazy per-directory loading so large trees do not block usability, directories sorted before files with stable ordering, and internal/transient directories (application metadata, common build and dependency directories) hidden by default but revealable. (`WISP-FR-RES-001..005`)

#### Scenario: Lazy expansion
- **WHEN** the user expands a directory in a large workspace
- **THEN** only that directory's entries are enumerated and shown, and the interface remains responsive

#### Scenario: Stable ordering
- **WHEN** a directory contains files and subdirectories
- **THEN** subdirectories are listed before files, each group in a stable predictable order

### Requirement: Filtering by name or path
The Resources panel SHALL provide case-insensitive filtering of visible resources by name or workspace-relative path. Full-text search is not required for R1. (`WISP-FR-RES-006..008`)

#### Scenario: Filter narrows the tree
- **WHEN** the user types "report" in the filter box
- **THEN** only resources whose name or relative path matches case-insensitively remain visible

### Requirement: Resource preview
The user SHALL be able to preview supported resources in-app: UTF-8 plain text, Markdown (source or safely rendered), common structured text (JSON, YAML, TOML, XML, source code as text), and common raster images. The preview SHALL identify path, type, and size when known. Binary detection and size limits MUST run before loading a whole file into memory; unsupported or oversized resources fall back to understandable metadata stating whether the resource can still be supplied to the provider or a tool. WISP MUST NOT render arbitrary file contents as executable UI. (`WISP-FR-RES-009..014`)

#### Scenario: Text preview
- **WHEN** the user previews a Markdown file
- **THEN** the content renders safely in-app with the file's path, type, and size shown

#### Scenario: Unsupported resource preview (AC-010)
- **WHEN** the user previews a file WISP cannot render
- **THEN** WISP shows path, type, and size when known, explains that direct preview is unavailable, and states whether the provider or an available tool can process it

#### Scenario: Oversized file
- **WHEN** the user previews a file exceeding the preview size limit
- **THEN** WISP shows metadata and an explanation instead of loading the full file into memory

### Requirement: Explicit context selection
The user SHALL be able to select one or more files (and optionally a directory as focus) as explicit context for the active session. Selected resources SHALL be visible near the composer before submission and individually removable. Every submitted message SHALL retain a record of its attached context. WISP MUST NOT imply that the whole workspace is automatically sent to the provider. (`WISP-FR-CTX-001..006`, `WISP-SEC-DATA-001`)

#### Scenario: Select resources as context (AC-003)
- **WHEN** the user selects two files in the Resources panel
- **THEN** both appear as context chips near the composer, either can be removed before sending, and the submitted message records the remaining selection

#### Scenario: No implied full upload
- **WHEN** a workspace is open with no explicit selection
- **THEN** the interface does not present the workspace contents as already shared with the provider

### Requirement: Resource convenience actions stay inside the normal mechanisms
Convenience actions on resources (ask about, summarise, compare, copy relative path, reveal in file manager) MAY be offered but MUST resolve to ordinary WISP interactions and MUST NOT bypass provider, tool, or approval mechanisms. (functional definition §11.5)

#### Scenario: Summarise action goes through the composer flow
- **WHEN** the user invokes "summarise this resource" on a file
- **THEN** WISP creates an ordinary message with that file as explicit context, subject to the same provider and tool policies as a typed request
