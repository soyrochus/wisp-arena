## ADDED Requirements

### Requirement: Workspace selection
WISP SHALL allow the user to select exactly one local directory as the active workspace using a native folder dialog. Selecting a workspace SHALL NOT write any WISP metadata into that directory (`WISP-FR-WS-001`, `WISP-FR-WS-004`).

#### Scenario: Select a readable workspace
- **WHEN** the user selects a readable local directory
- **THEN** that directory becomes the active workspace
- **AND** its immediate contents appear in the Resources panel
- **AND** the directory contains no new WISP files or folders

### Requirement: Workspace boundary enforcement
All resource operations SHALL be confined to the selected workspace after symlink/junction canonicalisation. Absolute paths, traversal sequences, and targets outside the workspace SHALL be rejected before any read or write (`WISP-TS-WS-001`–`003`, `WISP-SEC-001`).

#### Scenario: Reject traversal attempt
- **WHEN** a provider or tool request supplies a path containing `..` or an absolute path
- **THEN** WISP rejects the request with a clear error and records the attempt in activity

### Requirement: Hierarchical resource browsing
WISP SHALL present a lazy hierarchical tree of files and directories within the workspace. Directories SHALL expand on demand. The tree SHALL support refresh (`WISP-FR-WS-005`–`007`).

#### Scenario: Expand a folder
- **WHEN** the user expands a directory node in Resources
- **THEN** its immediate children are loaded and displayed without loading the entire subtree

### Requirement: Resource filtering
WISP SHALL support filtering the resource tree by name or path substring. Filtering SHALL be client-side and SHALL NOT affect the underlying workspace (`WISP-FR-WS-008`).

#### Scenario: Filter resources
- **WHEN** the user types a substring in the resource filter
- **THEN** only matching files and folders remain visible in the tree

### Requirement: Resource preview
WISP SHALL support safe preview of plain text, Markdown, common structured text formats, and common image formats inside the workspace. Binary and unsupported files SHALL show safe metadata or a placeholder (`WISP-FR-WS-009`–`010`).

#### Scenario: Preview a text file
- **WHEN** the user selects a supported text or Markdown resource
- **THEN** a readable preview appears without executing the file or requiring an external viewer

### Requirement: Explicit message context selection
The user SHALL be able to select one or more resources as explicit context for the next message. Selected resources SHALL be shown as chips and included with the message. Selection SHALL NOT copy file contents into the workspace metadata (`WISP-FR-WS-011`–`012`).

#### Scenario: Attach resources to a message
- **WHEN** the user selects files in Resources and sends a message
- **THEN** the message is sent together with the exact selected resource identities (paths) as context
