## ADDED Requirements

### Requirement: Stable validated artefact model
Every structured artefact SHALL have a stable session identity, validated WISP-owned data, and an originating operation. Invalid or unsupported artefacts SHALL render a safe textual/diagnostic fallback, and provider-generated executable code SHALL never become trusted application UI (`WISP-FR-ART-001`–`005`).

#### Scenario: Receive an unsupported artefact
- **WHEN** a provider emits a well-correlated but unsupported artefact kind
- **THEN** WISP preserves its safe title/type and renders a fallback card without executing payload content

#### Scenario: Receive invalid artefact data
- **WHEN** artefact content fails schema or size validation
- **THEN** WISP rejects interactive rendering and records a safe operation-visible failure

### Requirement: Native safe formatted text
WISP SHALL render Markdown through native widgets with paragraphs, headings, lists, emphasis, inline and fenced code, links, and basic tables where feasible. Code blocks SHALL be distinguishable and copyable; external links SHALL require explicit user action; arbitrary HTML or webviews SHALL not execute (`WISP-FR-ART-TEXT-001`–`003`).

#### Scenario: Render a Markdown response
- **WHEN** an assistant produces valid Markdown containing code and a link
- **THEN** WISP renders native formatted text, offers code copying, and opens the external destination only after explicit user action

### Requirement: Updatable progress artefact
WISP SHALL show determinate or indeterminate multi-step progress, distinguish known progress from generic activity, and update an existing progress artefact by stable identity rather than append unrelated messages (`WISP-FR-ART-PROG-001`–`003`).

#### Scenario: Update operation progress
- **WHEN** an operation publishes successive updates for the same progress artefact
- **THEN** WISP updates that artefact in place and clearly labels determinate or indeterminate state

### Requirement: In-history notifications
WISP SHALL support informational, warning, success, and error notifications in central history, and any notification requiring action SHALL expose the action there (`WISP-FR-ART-NOT-001`–`002`).

#### Scenario: Show an actionable warning
- **WHEN** an operation produces a warning requiring confirmation
- **THEN** the labelled warning and its action appear in the main interaction history

### Requirement: Readable copyable tables
WISP SHALL render valid structured tabular data as a table with a usable wide-content strategy and a conventional copy/export representation (`WISP-FR-ART-TBL-001`–`003`).

#### Scenario: Render a wide table
- **WHEN** a table exceeds the central panel width
- **THEN** the user can inspect all columns through scrolling, sizing, or expanded view and copy the data conventionally

### Requirement: Validated native forms
WISP SHALL render labelled short text, long text, boolean, number/integer, single-choice, and supported optional/freeform fields keyed by `InteractionId`. It SHALL distinguish required fields, show validation, and expose explicit Submit and Cancel actions (`WISP-FR-ART-FORM-001`–`005`).

#### Scenario: Complete a form
- **WHEN** the user fills every required supported field with valid values and submits
- **THEN** WISP emits one structured response and records a user-readable representation in session history

#### Scenario: Submit invalid form data
- **WHEN** a required value is missing or violates its declared constraint
- **THEN** WISP shows field-level validation and sends no response to the provider

### Requirement: Non-executable diagrams
WISP SHALL render pre-rendered raster diagrams and MAY render sanitized SVG or a safe WISP node-edge form through native code. It SHALL NOT execute JavaScript, HTML, Mermaid plug-ins, provider scripts, or native plug-ins, and SHALL preserve readable source/description on failure (`WISP-FR-ART-DIA-001`–`003`, `WISP-TS-SEC-007`).

#### Scenario: Reject active diagram content
- **WHEN** an SVG or diagram payload contains scripts or unsupported active content
- **THEN** WISP sanitizes or refuses rendering and preserves a safe textual description or source

### Requirement: File proposal artefact
A proposed file change SHALL identify its workspace-relative target, show proposed content and a before/after comparison where practical, and perform no mutation merely by being displayed (`WISP-FR-ART-FILE-001`–`004`).

#### Scenario: Preview a write proposal
- **WHEN** an operation proposes replacing a supported text file
- **THEN** central history shows the target and safe diff/preview while the workspace remains unchanged pending approval

### Requirement: Central approval artefact
Approval artefacts SHALL remain tied to the originating operation and SHALL render their action, target, provider, reason when known, scope choices, and current status in central history.

#### Scenario: Render a pending write approval
- **WHEN** a proposed write requires permission
- **THEN** the user can inspect and decide it without opening Activity and its state updates after resolution

