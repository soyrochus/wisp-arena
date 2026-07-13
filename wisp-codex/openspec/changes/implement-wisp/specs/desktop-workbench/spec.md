## ADDED Requirements

### Requirement: Native desktop shell
WISP SHALL run as a native Rust `egui`/`eframe` desktop application and SHALL NOT require a browser runtime, webview, local HTTP server, Node.js, or JavaScript (`WISP-TS-ARCH-002`).

#### Scenario: Launch the application shell
- **WHEN** the user starts WISP
- **THEN** a native desktop window becomes usable without launching a browser or waiting for a provider connection

### Requirement: Compact identity and control header
The header SHALL expose the active workspace, session, provider, model when known, provider or operation status, session and workspace actions, Resources and Activity toggles, settings, and a direct appearance switch (`WISP-FR-UI-001`, `WISP-FR-UI-010`).

#### Scenario: Inspect active context
- **WHEN** a workspace, session, provider, and model are active
- **THEN** their identities and current status are visible or directly accessible from the compact header

### Requirement: Three-region workbench layout
WISP SHALL render Resources on the left expanded by default, chronological interaction in the largest central region, and Activity on the right collapsed by default. The central region SHALL contain messages, artefacts, approvals, interaction requests, and a bottom composer (`WISP-FR-UI-002`–`009`).

#### Scenario: Open a workspace in the default layout
- **WHEN** the user opens a readable workspace
- **THEN** Resources is expanded, Activity is collapsed, and the central interaction surface retains the largest available width

#### Scenario: Complete an interaction without Activity
- **WHEN** an operation requests approval or structured input while Activity is collapsed
- **THEN** the actionable request appears in central history and can be completed there

### Requirement: Responsive resize behavior
The layout SHALL preserve access to the composer, pending interaction or approval, and panel toggles at supported window sizes, collapsing Activity before allowing the central surface to become unusable (`WISP-QA-UI-001`–`002`).

#### Scenario: Narrow the application window
- **WHEN** horizontal space falls below the wide-layout threshold
- **THEN** Activity collapses first while central history, composer, pending actions, and panel toggles remain usable

### Requirement: Composer behavior
The composer SHALL support multiline text, explicit selected-resource chips, send, operation cancellation, and provider/model indication. It SHALL reject an empty ordinary message and SHALL provide an explicit send action plus a conventional unambiguous keyboard shortcut (`WISP-FR-CHAT-001`–`005`).

#### Scenario: Submit a multiline request with context
- **WHEN** the user enters non-empty multiline text, retains selected resources, and invokes Send
- **THEN** WISP emits one message command containing the text and exact visible resource selection

#### Scenario: Reject an empty request
- **WHEN** the composer contains no text and no valid structured-interaction response
- **THEN** Send does not start an agent operation

### Requirement: Runtime light and dark themes
WISP SHALL provide centrally defined light and dark themes, SHALL apply a header-initiated change immediately without restart, and SHALL persist the selection (`WISP-FR-UI-011`–`012`, `WISP-TS-UI-003`–`005`).

#### Scenario: Switch appearance
- **WHEN** the user changes from light to dark using the header control
- **THEN** all application regions adopt the dark theme immediately and the choice remains after restart

### Requirement: Accessible core operation
Core session selection, panel toggling, message submission, cancellation, approval decisions, and form submission SHALL be keyboard reachable; focus SHALL remain visible; and approval SHALL NOT use an ambiguous default key. Status SHALL use labels or icons in addition to color (`WISP-QA-ACC-001`–`006`).

#### Scenario: Resolve a request by keyboard
- **WHEN** a keyboard-only user navigates to a pending approval
- **THEN** focus is visible and each allow or reject action requires an explicit distinguishable choice

### Requirement: Knowledge-worker language and visual scope
The ordinary UI SHALL use workspace, file, session, provider, and action terminology, SHALL keep provider or SDK terms in optional diagnostics, and SHALL NOT present IDE, terminal, or source-code actions as the default experience (`WISP-QA-USAB-001`–`003`).

#### Scenario: Display a provider failure
- **WHEN** a provider emits an SDK-specific connection error
- **THEN** the main surface presents a plain-language failure and next action while technical terminology remains in expandable diagnostics

