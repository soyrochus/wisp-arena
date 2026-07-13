# app-shell

Native desktop shell: window, header, three-region layout, theming, responsive behaviour, and application lifecycle. Covers `WISP-FR-UI-*`, `WISP-QA-UI-*`, `WISP-FR-APP-*`, `WISP-TS-UI-*`, `WISP-TS-ARCH-002/-003`, `WISP-TS-PKG-001`.

## ADDED Requirements

### Requirement: Native desktop application
WISP SHALL be a native Rust desktop application built with egui/eframe. It MUST NOT require a browser runtime, webview, local web server, Node.js, or JavaScript, and the egui update/render cycle MUST remain free of blocking filesystem, provider, persistence, and tool operations. (`WISP-TS-ARCH-002`, `WISP-TS-ARCH-003`)

#### Scenario: Application starts as a native window
- **WHEN** the WISP executable is launched
- **THEN** a native desktop window opens without starting any browser, webview, or local HTTP server

#### Scenario: UI thread stays responsive during provider work
- **WHEN** a provider operation or file read is in progress
- **THEN** the window continues to repaint and respond to input, because all blocking work runs on the async runtime, not the UI thread

### Requirement: Compact header with status and controls
The application header SHALL show the active workspace name, session title, provider identity, model identity when known, and provider status, and SHALL give access to session creation/selection, workspace actions, Resources/Activity panel toggles, the appearance switch, and settings, without occupying excessive vertical space. (`WISP-FR-UI-001`, `WISP-FR-UI-010`)

#### Scenario: Header reflects active context
- **WHEN** a workspace and session are active with a ready provider
- **THEN** the header displays the workspace name, session title, provider identity, model when reported, and a readable provider status

#### Scenario: Header controls are directly accessible
- **WHEN** the user looks at the header
- **THEN** controls for creating/selecting sessions, toggling the Resources and Activity panels, switching appearance, and opening settings are available without opening nested menus

### Requirement: Three-region layout
WISP SHALL use a three-region layout: a Resources panel on the left (expanded by default after a workspace opens), the main interaction surface in the centre receiving the largest share of width, and an Activity panel on the right (collapsed by default). The message composer SHALL remain at the bottom of the main surface while history scrolls above it. Side panels SHALL be collapsible, and expanding the Activity panel MUST NOT replace or obscure the main interaction history. (`WISP-FR-UI-002..008`)

#### Scenario: Default layout after opening a workspace
- **WHEN** the user opens a workspace
- **THEN** the Resources panel is expanded, the Activity panel is collapsed, and the central surface has the largest width share

#### Scenario: Composer stays anchored
- **WHEN** the session history grows beyond the visible area
- **THEN** the history scrolls while the composer remains visible at the bottom

### Requirement: Responsive resizing
The user SHALL be able to resize the window without losing access to the composer, the active interaction request, or the panel toggles. When horizontal space is limited, side panels SHALL collapse before the main interaction surface becomes unusable. (`WISP-QA-UI-001`, `WISP-QA-UI-002`)

#### Scenario: Narrow window keeps essentials
- **WHEN** the user shrinks the window to a narrow width
- **THEN** the Activity panel collapses automatically, the Resources panel can be collapsed, and the composer, pending interaction, and panel toggles remain reachable

### Requirement: Light and dark appearance with header toggle
WISP SHALL implement a light appearance and a dark appearance, switchable directly from the header without opening a settings dialog. Switching SHALL take effect immediately without restart, and the selection SHALL persist across restarts. All text and controls MUST remain readable in both appearances. (`WISP-FR-UI-010..012`, `WISP-QA-ACC-004`, `WISP-TS-UI-003`, `WISP-TS-UI-004`)

#### Scenario: Toggle switches theme instantly
- **WHEN** the user activates the header appearance switch
- **THEN** the entire interface re-renders in the other theme in the same session without restart

#### Scenario: Theme persists
- **WHEN** the user selects the dark appearance and restarts WISP
- **THEN** the application starts in the dark appearance

### Requirement: Material-resembling visual style
The visual style SHALL resemble Google's Material Design language — minimalist and sharp, flat surfaces with restrained relief such as subtle elevation, shadows, and rounded corners — implemented entirely through central egui theme configuration in `theme.rs`. Widgets MUST NOT hard-code colours that bypass the theme, and no Material component library or web stack may be introduced. Pixel-perfect Material emulation is explicitly not required. (`WISP-QA-UI-003`, `WISP-TS-UI-005`)

#### Scenario: Centralised theming
- **WHEN** a theme colour is changed in the central theme definition
- **THEN** all widgets reflect the change, because no widget bypasses the theme with hard-coded colours

### Requirement: Startup lifecycle
On first launch WISP SHALL present a clear path to selecting a workspace and a provider. On subsequent launches it SHALL attempt to restore the last workspace and session; if the workspace is missing it SHALL explain the condition and let the user select another. The window SHALL become usable before provider startup completes, and provider startup failure MUST NOT prevent use of the mock provider, local browsing, or stored sessions. (`WISP-FR-APP-001..004`, `WISP-TS-PKG-001`, `WISP-TS-COP-010`)

#### Scenario: Window before provider
- **WHEN** WISP starts while the Copilot provider is still starting or failing
- **THEN** the native window is already usable for browsing local resources and reading prior sessions, with provider state shown in the header

#### Scenario: Missing previous workspace
- **WHEN** WISP starts and the previously active workspace directory no longer exists
- **THEN** WISP explains that the workspace cannot be restored and offers workspace selection, and the application remains usable

### Requirement: Orderly shutdown
Ordinary shutdown SHALL preserve completed session history and preferences. If an operation is active at close, WISP SHALL request confirmation or cancel the local operation cleanly. Shutdown SHALL follow the order: block new operations, resolve the active operation, invalidate pending approvals/interactions, flush WISP state, disconnect provider sessions, stop the provider client, flush logs, close the window, with a bounded forced timeout after best-effort cleanup. (`WISP-FR-APP-005`, `WISP-FR-APP-006`)

#### Scenario: Close during active operation
- **WHEN** the user closes the window while an operation is running
- **THEN** WISP asks for confirmation or cancels the operation cleanly before exiting, and no session data is lost

### Requirement: Keyboard accessibility
Core actions — message submission, cancellation, session selection, panel toggling, and approval decisions — SHALL be reachable by keyboard with visible focus. An approval MUST NOT be grantable through an ambiguous default keyboard action, and status MUST NOT be communicated through colour alone. (`WISP-QA-ACC-001..003`, `WISP-QA-ACC-005`, `WISP-QA-ACC-006`)

#### Scenario: Approval requires deliberate keys
- **WHEN** an approval artefact has keyboard focus and the user presses a generic confirmation key such as Enter
- **THEN** the approval is not granted unless the focus is explicitly on the approval's allow control
