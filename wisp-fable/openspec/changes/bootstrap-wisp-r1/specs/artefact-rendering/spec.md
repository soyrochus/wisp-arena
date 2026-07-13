# artefact-rendering

Validated structured artefacts rendered natively in the main interaction surface. Covers `WISP-FR-ART-*` and tech spec §17.6–§17.9.

## ADDED Requirements

### Requirement: Artefact integrity and safety
Every structured artefact SHALL have a stable identity within its session and SHALL be validated before rendering. Unsupported artefacts fall back to a safe card with type, title, and diagnostic detail. Provider-generated executable code MUST NOT be treated as trusted application UI, and interactive artefacts SHALL return structured responses to the requesting operation. Renderers are compiled in; no dynamic renderer loading. (`WISP-FR-ART-001..005`)

#### Scenario: Unsupported artefact fallback
- **WHEN** an operation produces an artefact type WISP does not support
- **THEN** a safe fallback card shows the type, title, and diagnostic detail instead of failing or rendering unknown content

#### Scenario: Invalid artefact data
- **WHEN** an artefact fails validation
- **THEN** it renders as a diagnostic fallback and the invalid payload never drives interactive UI

### Requirement: Markdown rendering
WISP SHALL render Markdown through native widgets — paragraphs, headings, lists, emphasis, inline code, fenced code blocks, links, and basic tables where feasible — without embedding HTML or a webview. Code blocks MUST be visually distinct and copyable (syntax highlighting optional in R1); links MUST be visibly identifiable and require explicit user action before opening externally. (`WISP-FR-ART-TEXT-001..003`, tech spec §17.6, `WISP-TS-SEC-006`)

#### Scenario: Code block copy
- **WHEN** an assistant response contains a fenced code block
- **THEN** the block renders visually distinct with a working copy action

#### Scenario: Link requires a click
- **WHEN** a response contains a URL
- **THEN** the link is identifiable and opens in an external application only after explicit user action

### Requirement: Progress artefacts
WISP SHALL show progress artefacts for multi-step operations, updating in place rather than emitting a new message per update, with wording that distinguishes known progress from indeterminate activity. (`WISP-FR-ART-PROG-001..003`)

#### Scenario: In-place update
- **WHEN** an operation reports progress 2/5 and then 3/5
- **THEN** one progress artefact updates rather than two separate messages appearing

### Requirement: Notification artefacts
WISP SHALL support informational, warning, success, and error notifications in the main history; a notification requiring action SHALL expose that action in the main surface. States MUST be distinguishable by label or icon, not colour alone. (`WISP-FR-ART-NOT-001`, `WISP-FR-ART-NOT-002`, `WISP-QA-ACC-005`, `WISP-QA-ACC-006`)

#### Scenario: Actionable notification
- **WHEN** an operation produces a warning notification with a retry action
- **THEN** the notification and its action render in the main interaction surface, not only in the Activity panel

### Requirement: Table artefacts
Structured tabular data SHALL render as a table that stays readable when wider than the central panel (scrolling, column sizing, or an expanded view), with copyable content in a conventional format. (`WISP-FR-ART-TBL-001..003`)

#### Scenario: Wide table
- **WHEN** a table wider than the central panel is produced
- **THEN** the table remains readable through horizontal scrolling or an expanded view

### Requirement: Form artefacts
WISP SHALL render structured forms with labelled fields (short text, long text, single choice, multiple choice, boolean, numeric, and date when supported), distinguishing required from optional fields, applying declared validation before submission, and offering submit and cancel. Submitted values SHALL be recorded readably in the session and returned to the operation as structured data. Form state is keyed by interaction ID, not widget position; validation runs during rendering, on submit, and in the Interaction Broker. (`WISP-FR-ART-FORM-001..005`, tech spec §17.8)

#### Scenario: Submit a structured form (AC-008)
- **WHEN** the user completes required fields of a valid form artefact and submits
- **THEN** WISP validates the values, returns structured data to the requesting operation, and records a readable representation in the session history

#### Scenario: Validation failure
- **WHEN** the user submits a form with an empty required field
- **THEN** submission is blocked with a field-level message and nothing is returned to the operation

### Requirement: Diagram and image artefacts
Diagrams SHALL be supported through pre-rendered raster images, sanitised SVG rendered natively, or a simple declarative node-edge structure. Rendering MUST NOT execute provider-supplied scripts; SVG is sanitised before native rendering; an unrenderable diagram SHALL preserve a readable source or description. (`WISP-FR-ART-DIA-001..003`, `WISP-TS-SEC-007`, tech spec §17.9)

#### Scenario: SVG with script
- **WHEN** a provider supplies an SVG containing script or event-handler content
- **THEN** the unsafe content is stripped before rendering or the diagram falls back to its textual source

### Requirement: File preview and proposed-change artefacts
A proposed file change SHALL render as a dedicated artefact identifying the target workspace-relative path, showing a before/after comparison or diff where practical. Displaying a proposal MUST NOT modify the file. (`WISP-FR-ART-FILE-001..004`)

#### Scenario: Proposal shows a diff without writing
- **WHEN** the provider proposes replacing `reports/summary.md`
- **THEN** an artefact shows the target path and a diff, and the file on disk is unchanged until approval and application
