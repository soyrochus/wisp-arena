## ADDED Requirements

### Requirement: Correlated message operation
Submitting a valid message SHALL create one WISP operation associated with the active workspace, session, provider, model, user message, and exact explicit context. Provider callbacks SHALL be translated to correlated WISP events rather than invoked as UI callbacks (`WISP-TS-ARCH-012`, `WISP-TS-COP-016`).

#### Scenario: Start an operation
- **WHEN** a ready provider receives a valid submitted message
- **THEN** WISP records the message/context and creates a correlated operation before processing provider output

### Requirement: Validated operation state machine
An operation SHALL expose created/starting, running, waiting for approval, waiting for input, waiting for a tool, cancelling, completed, cancelled, or failed semantics. Completed, cancelled, and failed SHALL be terminal; exactly one terminal transition is allowed; and current state SHALL be visible (`WISP-FR-OP-001`–`003`).

#### Scenario: Complete normally
- **WHEN** a running provider operation emits successful completion
- **THEN** WISP records one `Completed` terminal state and no longer presents the operation as active

#### Scenario: Receive an event after terminal state
- **WHEN** any state-changing provider event arrives after completion, cancellation, or failure
- **THEN** WISP ignores it for domain state and records only a redacted diagnostic

### Requirement: Bounded streaming response
When supported, WISP SHALL display incremental assistant output in one in-progress response and distinguish it from completed output. Delta transport SHALL be bounded or coalesced, and the final message SHALL reconcile with accumulated deltas without duplication (`WISP-FR-CHAT-006`–`008`, `WISP-TS-ARCH-013`–`014`, `WISP-TS-COP-017`).

#### Scenario: Stream and reconcile a response
- **WHEN** the provider emits multiple text deltas followed by a final message
- **THEN** WISP incrementally updates one assistant entry and completes it with no duplicated text

#### Scenario: UI consumes slowly
- **WHEN** provider deltas arrive faster than the UI can render
- **THEN** WISP coalesces or applies bounded backpressure without unbounded memory growth or losing terminal/control events

### Requirement: Local-first cancellation
The user SHALL cancel an active operation. WISP SHALL mark cancellation in progress, invalidate pending approvals/interactions, stop further local tools where possible, request provider abort, and reach local `Cancelled` within a bounded timeout even without acknowledgement. Partial output SHALL remain visible as incomplete (`WISP-FR-OP-004`–`006`, `WISP-TS-COP-020`–`021`).

#### Scenario: Provider acknowledges cancellation
- **WHEN** the user cancels and the provider acknowledges abort
- **THEN** local tools stop, pending requests invalidate, partial output remains incomplete, and the operation terminates as cancelled

#### Scenario: Provider ignores cancellation
- **WHEN** the provider does not acknowledge before timeout
- **THEN** WISP still reaches local `Cancelled` and ignores all late results except redacted diagnostics

### Requirement: Single active operation in R1
WISP SHALL permit at most one active agent operation across the application and SHALL explain why a second operation cannot start. Pending requests SHALL remain owned by the correct session and operation (`WISP-FR-OP-007`–`008`).

#### Scenario: Attempt a concurrent send
- **WHEN** the user tries to send from another session while an operation is active
- **THEN** WISP refuses the new operation with a plain explanation and preserves the active operation's ownership

### Requirement: Typed recoverable errors
Provider, workspace, tool, interaction, persistence, configuration, cancellation, and internal failures SHALL map to typed WISP errors containing a safe summary, reasonable next action, redacted diagnostic code, and relevant correlation. Raw SDK errors, secrets, and unrestricted internal paths SHALL NOT be ordinary UI content (`WISP-FR-ERR-001`–`012`, `WISP-TS-COP-039`).

#### Scenario: Provider response is malformed
- **WHEN** the adapter cannot validate a provider response
- **THEN** the operation fails clearly, existing history and workspace remain intact, and redacted diagnostics are available

#### Scenario: Tool execution fails
- **WHEN** a validated tool cannot complete
- **THEN** the operation receives a structured failure and the main interaction surface explains the impact and next action

### Requirement: Reasoning-event suppression
Provider reasoning text or deltas SHALL NOT be displayed, saved in session history, activity, or logs, or described as audited fact. Their occurrence MAY only update a generic working status (`WISP-FR-ACT-007`, `WISP-TS-COP-019`, `WISP-TS-OBS-001`).

#### Scenario: Provider emits reasoning deltas
- **WHEN** the adapter receives provider reasoning content
- **THEN** the text is discarded before user-visible or durable sinks and only a generic working status may change

### Requirement: Clean active-operation shutdown
Closing WISP during an operation SHALL require confirmation or clean local cancellation before exit. New work SHALL stop, pending responses SHALL invalidate, canonical state SHALL flush, providers SHALL disconnect, and shutdown SHALL complete within a bounded best-effort timeout (`WISP-FR-APP-006`).

#### Scenario: Close during streaming
- **WHEN** the user confirms closing WISP while an operation streams
- **THEN** WISP follows cancellation and flush ordering before closing or reaches the documented forced timeout without executing further local tools

