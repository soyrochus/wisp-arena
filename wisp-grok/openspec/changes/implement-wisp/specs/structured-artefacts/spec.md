## ADDED Requirements

### Requirement: Markdown artefact rendering
WISP SHALL render Markdown artefacts safely using a native parser and widgets. Unsafe constructs (scripts, raw HTML that could execute) SHALL be stripped or escaped (`WISP-FR-ART-001`–`002`).

#### Scenario: Render Markdown response
- **WHEN** an agent returns a Markdown artefact
- **THEN** it is displayed with headings, lists, code, and links rendered natively and safely

### Requirement: Progress artefact
WISP SHALL render progress artefacts showing operation progress with optional message and percentage (`WISP-FR-ART-003`).

#### Scenario: Show progress
- **WHEN** the provider emits a progress update
- **THEN** a progress indicator appears in the central history and is updated in place

### Requirement: Notification artefact
WISP SHALL render notification artefacts (info, warning, error) that remain visible in history (`WISP-FR-ART-004`).

#### Scenario: Receive notification
- **WHEN** the agent emits a notification
- **THEN** it appears as a distinct card in the interaction history

### Requirement: Form artefact and validation
WISP SHALL render form artefacts for structured elicitation, accept a safe R1 subset of JSON Schema (object root, primitive and enum fields), validate on submit, and return structured data or cancellation (`WISP-FR-INT-001`–`003`, `WISP-TS-INT-001`).

#### Scenario: Submit valid form
- **WHEN** the user fills a supported form and submits
- **THEN** validated values are returned to the waiting operation and a readable representation is stored in history

### Requirement: Table artefact
WISP SHALL render tabular artefacts as readable native tables (`WISP-FR-ART-005`).

#### Scenario: Display table
- **WHEN** the agent returns a table artefact
- **THEN** it is shown as a formatted table with headers

### Requirement: File proposal / diff artefact
WISP SHALL render proposed file changes with target path, proposed content or diff, and before/after information where practical. The artefact itself SHALL perform no mutation (`WISP-FR-ART-006`–`008`).

#### Scenario: Preview a write proposal
- **WHEN** a controlled write tool proposes replacing a supported text file
- **THEN** the user sees a clear proposal (path + content or diff) and must approve before any change occurs

### Requirement: Approval artefact
Approval requests SHALL be rendered as first-class artefacts in the central interaction surface. They SHALL show the proposed action, scope choices (once / for-session / reject), and SHALL NOT be the only location for actionable items (`WISP-FR-APPROVAL-001`–`003`).

#### Scenario: Approve from central surface
- **WHEN** an operation requires approval
- **THEN** the approval card appears in the main history and can be decided there

### Requirement: Safe unsupported artefact fallback
Unknown or invalid artefact types SHALL render a safe textual diagnostic without crashing or executing provider content (`WISP-FR-ART-009`).

#### Scenario: Receive unknown artefact
- **WHEN** the provider returns an unsupported artefact kind
- **THEN** a readable explanation card is shown and the session remains usable
