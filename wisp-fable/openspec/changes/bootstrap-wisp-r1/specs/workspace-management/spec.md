# workspace-management

Workspace selection, boundary guarantees, recent workspaces, switching, and refresh. Covers `WISP-FR-WS-*`, `WISP-TS-WS-*`, and the workspace parts of `WISP-FR-ERR-*`.

## ADDED Requirements

### Requirement: Workspace selection through a native dialog
The user SHALL be able to select one local directory as the active workspace through a native directory-selection dialog. After selection WISP SHALL clearly display the workspace name and path. (`WISP-FR-WS-001`, `WISP-FR-WS-002`)

#### Scenario: Open a workspace (AC-001)
- **WHEN** the user selects a readable local directory
- **THEN** it becomes the active workspace, its immediate contents appear in the expanded Resources panel, and the header shows the workspace name

### Requirement: Workspace boundary is fixed and clean
WISP MUST NOT silently broaden the selected workspace boundary to a parent directory or another location. Opening a workspace MUST NOT create or modify files inside it; WISP application metadata SHALL be stored in the platform application-data location, never written into the workspace merely because it was opened. (`WISP-FR-WS-003`, `WISP-FR-WS-004`, `WISP-FR-PERS-007`, `WISP-TS-WS-003`)

#### Scenario: Opening leaves the directory untouched
- **WHEN** the user opens a workspace directory
- **THEN** no file or hidden metadata is created or modified inside that directory by the act of opening it

### Requirement: Recent workspaces
WISP SHALL maintain a bounded list of recently opened workspaces and let the user reopen one without browsing again. Inaccessible entries SHALL be identified as unavailable rather than causing failure. (`WISP-FR-WS-005..007`)

#### Scenario: Reopen a recent workspace
- **WHEN** the user picks an available entry from the recent-workspaces list
- **THEN** that workspace opens without a directory dialog

#### Scenario: Unavailable recent workspace
- **WHEN** a recent workspace directory has been deleted
- **THEN** the entry is shown as unavailable and selecting it produces an explanation, not a crash or silent removal

### Requirement: Switching and closing workspaces
The user SHALL be able to close the active workspace and switch to another. When an operation is active, switching SHALL require the operation to be completed, cancelled, or explicitly abandoned first, preventing state loss. (`WISP-FR-WS-008..010`)

#### Scenario: Switch during an active operation
- **WHEN** the user attempts to switch workspaces while an agent operation is running
- **THEN** WISP requires the operation to finish or be cancelled/abandoned before the switch proceeds

### Requirement: Workspace refresh and change detection
The user SHALL be able to refresh the resource view manually, and WISP SHOULD detect relevant external file changes and update the view without an application restart. (`WISP-FR-WS-011`, `WISP-FR-WS-012`)

#### Scenario: External change appears
- **WHEN** a file is added to the workspace by another program
- **THEN** the resource tree reflects the addition after automatic detection or a manual refresh

### Requirement: Workspace error handling
WISP SHALL handle workspace errors understandably: workspace removed or renamed, permission denied, file removed while selected, file changed while previewed, resource too large for preview, unsupported encoding, and insufficient disk space during a write. A selected resource that no longer exists SHALL be marked unavailable and removable from context. (`WISP-FR-ERR-008`, workspace error list of functional definition §21.3)

#### Scenario: Selected file disappears
- **WHEN** a file selected as context is deleted externally
- **THEN** WISP marks it unavailable in the context display and the user can remove it before sending
