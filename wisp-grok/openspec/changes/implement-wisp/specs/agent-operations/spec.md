## ADDED Requirements

### Requirement: Single active operation
WISP SHALL permit at most one active agent operation at a time across the whole application. Submission while an operation is active SHALL be rejected with a clear explanation (`WISP-FR-OP-001`).

#### Scenario: Block second operation
- **WHEN** an operation is in progress and the user attempts to send another message
- **THEN** the second submission is rejected until the first operation reaches a terminal state

### Requirement: Message submission with context
A user message SHALL be submitted together with any explicitly selected resources as context. Empty messages (no text and no pending interaction response) SHALL be rejected (`WISP-FR-CHAT-001`–`005`).

#### Scenario: Send message with attached resources
- **WHEN** the user composes text, keeps resource chips selected, and invokes send
- **THEN** a single operation starts containing the text and the exact selected resource paths

### Requirement: Streaming assistant output
Assistant responses SHALL be streamed incrementally. Partial text SHALL be displayed as it arrives and coalesced into a final message (`WISP-FR-OPS-002`–`003`).

#### Scenario: Observe incremental response
- **WHEN** the provider streams a long answer
- **THEN** the user sees text appear progressively in the history without waiting for the complete response

### Requirement: Operation cancellation
The user SHALL be able to cancel an active operation. Cancellation SHALL attempt to abort the provider, invalidate pending interactions/approvals, stop further local tool dispatch, and reach a terminal Cancelled state within a bounded timeout (`WISP-FR-OPS-004`–`005`, `WISP-TS-COP-005`).

#### Scenario: Cancel during streaming
- **WHEN** the user cancels while the provider is still streaming
- **THEN** the operation ends in Cancelled state, pending approvals are cleared, and a visible record is added to activity

### Requirement: Late event handling
Late events from a terminated or cancelled operation SHALL be ignored for state changes and retained only as redacted diagnostic activity entries (`WISP-TS-COP-021`).

#### Scenario: Receive event after cancel
- **WHEN** a provider event arrives after the local operation has already been cancelled
- **THEN** the event does not alter session state and is recorded only for diagnostics

### Requirement: Typed user-facing errors
All failures visible to the user SHALL be represented as typed WispError categories with safe, non-sensitive summaries and suggested next actions. Raw provider or system details SHALL remain in diagnostics (`WISP-TS-APP-004`, `WISP-FR-ERR-*`).

#### Scenario: Show safe error
- **WHEN** a provider or tool failure occurs
- **THEN** the user receives a clear, actionable message while secrets and stack traces stay out of the main history
