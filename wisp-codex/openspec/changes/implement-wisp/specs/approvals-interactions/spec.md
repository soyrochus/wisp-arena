## ADDED Requirements

### Requirement: Plain central approval request
Every approval request SHALL appear in central interaction history and identify in plain language the exact action, workspace-relative target or command where applicable, requesting provider, and reason when available. It SHALL not be actionable only through Activity (`WISP-SEC-APP-001`–`005`).

#### Scenario: Request file replacement approval
- **WHEN** a provider requests replacement of `reports/summary.md`
- **THEN** central history shows that action, target, provider, available reason, and explicit decision choices before any mutation

### Requirement: Explicit approval decisions and scope
R1 SHALL support Reject and Allow once, plus Allow for this session only for safely scoped policy keys. It SHALL NOT execute before approval. Rejection SHALL prevent execution and return structured denial. Session grants SHALL expire at application restart and SHALL never imply approval of every action in the session (`WISP-SEC-APP-006`–`009`).

#### Scenario: Allow once
- **WHEN** the user chooses Allow once for a pending exact write
- **THEN** only that fingerprinted action may execute and no reusable grant remains

#### Scenario: Reject a write
- **WHEN** the user chooses Reject
- **THEN** the resource remains unchanged, the provider receives structured denial, and the operation treats rejection as a normal outcome

#### Scenario: Restart after session allowance
- **WHEN** WISP restarts after an Allow for this session decision
- **THEN** the prior in-memory grant is absent and the next consequential matching request requires a new decision

### Requirement: Exact-action approval fingerprint
The Approval Broker SHALL fingerprint the originating operation, tool, target, content or argument digest, and policy version. Approval SHALL authorize no materially different action; a change while pending SHALL invalidate the request and require a new one (`WISP-SEC-APP-010`–`011`, `WISP-TS-APP-002`).

#### Scenario: Content changes after approval
- **WHEN** approved proposed content differs from content presented for execution
- **THEN** WISP invalidates the approval and performs no mutation until a new proposal is reviewed

### Requirement: Pending-only single resolution
An approval response SHALL be accepted only once while its request is pending. Terminated, cancelled, expired, superseded, or already-resolved requests SHALL reject all later decisions, and operation termination SHALL invalidate pending approvals (`WISP-SEC-APP-012`, `WISP-TS-APP-001`).

#### Scenario: Late approval click
- **WHEN** the user invokes Allow after the originating operation was cancelled
- **THEN** the broker rejects the decision and no tool action executes

### Requirement: Asynchronous provider permission bridge
Provider permission callbacks SHALL translate to stable WISP approval IDs correlated with original provider request, session, and operation IDs, then await the broker asynchronously without blocking an OS or UI thread. Session approval caches SHALL be WISP-owned (`WISP-TS-COP-028`–`031`).

#### Scenario: Copilot permission callback waits
- **WHEN** Copilot requests permission during an operation
- **THEN** the handler awaits the user's broker decision while the desktop remains responsive and cancellation can resolve the wait safely

### Requirement: Validated form elicitation
Provider form schemas SHALL be untrusted and validated before rendering. R1 SHALL accept an object root with supported string, boolean, integer, number, and single-choice enumeration fields; unsupported nested structures, arrays, or modes SHALL return an explicit unsupported/cancelled result. Submitted values SHALL be validated again before provider return (`WISP-TS-COP-032`–`033`).

#### Scenario: Submit a supported form
- **WHEN** Copilot requests a valid supported schema and the user submits valid values
- **THEN** the broker records a readable response and returns correlated structured data to the waiting handler

#### Scenario: Reject an unsupported schema
- **WHEN** a provider requests an unsupported nested or active interaction schema
- **THEN** WISP explains the limitation safely, renders no executable UI, and returns unsupported or cancelled without crashing

### Requirement: Correlated question interaction
Free-form or choice questions SHALL become WISP interaction requests associated with their originating session and operation. A response SHALL be recorded readably and returned as structured data; a question from an inactive or terminal operation SHALL be rejected (`WISP-TS-COP-034`–`035`).

#### Scenario: Answer a provider question
- **WHEN** the active operation asks a supported question and the user responds
- **THEN** WISP records the answer in session history and returns it only to that waiting operation

### Requirement: Explicit interaction cancellation
Every form and question SHALL offer a clear cancel path. Cancelling SHALL resolve the waiting handler with a structured cancellation outcome and SHALL NOT be presented as an application failure (`WISP-FR-ART-FORM-004`, `WISP-FR-ERR-011`).

#### Scenario: Cancel a form
- **WHEN** the user chooses Cancel on a pending form
- **THEN** WISP closes that request, records cancellation, and returns a structured non-crash outcome to the provider

### Requirement: Durable approval audit
The session activity record SHALL persist each approval request and decision with scope, exact target, provider, operation, and resulting action outcome, without secrets (`WISP-SEC-APP-009`).

#### Scenario: Review a completed approval
- **WHEN** the user later inspects a session containing an approved write
- **THEN** Activity shows who requested what, the chosen scope, correlated operation, and execution result

