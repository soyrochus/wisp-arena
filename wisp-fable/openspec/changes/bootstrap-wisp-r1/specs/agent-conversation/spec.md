# agent-conversation

Composer, message submission, streaming display, operation status, cancellation, and concurrency. Covers `WISP-FR-CHAT-*`, `WISP-FR-OP-*`, and the conversation parts of `WISP-FR-ERR-*`.

## ADDED Requirements

### Requirement: Message composition and submission
The composer SHALL accept multi-line text, clearly show selected resource context, and submit via an explicit send action and a conventional keyboard shortcut (Enter to send, Shift+Enter for newline). Empty messages MUST NOT be submitted unless they accompany a valid structured interaction response. (`WISP-FR-CHAT-001..005`)

#### Scenario: Send with context
- **WHEN** the user types a request with two context files attached and presses Enter
- **THEN** the message submits with its context recorded, appears in the history, and an operation starts

#### Scenario: Empty message blocked
- **WHEN** the user presses send with an empty composer and no pending structured response
- **THEN** nothing is submitted

### Requirement: Streaming display
When the provider supports streaming, WISP SHALL display incremental assistant output, visually distinguishing in-progress from completed output. Partial output received before cancellation or failure SHALL remain visible, marked incomplete. High-volume deltas MUST be coalesced or bounded so a slow UI cannot cause unbounded memory growth. (`WISP-FR-CHAT-006..008`, `WISP-TS-ARCH-013`)

#### Scenario: Stream a response (AC-004)
- **WHEN** the user submits a valid message with a ready provider
- **THEN** the operation enters running, incremental output appears in the main surface, and the operation ends in a clear completed, cancelled, or failed state

#### Scenario: Partial output on cancel
- **WHEN** an operation is cancelled mid-stream
- **THEN** the partial text remains visible and is marked as incomplete

### Requirement: Operation status visibility
The current operation state (queued, running, waiting for approval, waiting for user input, waiting for a tool, completed, cancelled, failed) SHALL be visible, terminal states SHALL be unambiguous, and WISP MUST NOT present an operation as active after local cancellation is accepted. (`WISP-FR-OP-001..003`)

#### Scenario: Waiting state shown
- **WHEN** an operation is blocked on an approval decision
- **THEN** the interface shows the operation as waiting for approval, not as generically running

### Requirement: Cancellation
The user SHALL be able to cancel an active operation. Cancellation SHALL stop further local tool execution where technically possible; if the provider cannot confirm, the local operation still becomes Cancelled and late results are ignored except for diagnostics. The cancel control MUST NOT be triggerable accidentally. (`WISP-FR-OP-004..006`, AC-005)

#### Scenario: Cancel an operation (AC-005)
- **WHEN** the user cancels a running operation
- **THEN** local tool execution stops where possible, the operation is marked cancelled, partial output stays visible as incomplete, and late provider results are ignored except for diagnostics

### Requirement: Single active operation
R1 SHALL allow at most one active agent operation across the application. While one is active, the interface SHALL explain why another cannot start rather than silently ignoring input. Pending approvals and interaction requests SHALL remain associated with their correct session and operation. (`WISP-FR-OP-007`, `WISP-FR-OP-008`, functional definition §24.1.16)

#### Scenario: Second submission blocked with explanation
- **WHEN** the user tries to send a message while an operation is running
- **THEN** the composer indicates that one operation is already active and the new message is not submitted

### Requirement: Operation errors surface usefully
Errors affecting the current action SHALL appear in the main interaction surface with an explanation of what failed and what to do next; technical detail goes to the Activity panel or an expandable view. Provider failures MUST NOT corrupt the workspace or make WISP history unreadable, and when provider continuation fails the user SHOULD be able to start a new provider operation from the visible history. (`WISP-FR-ERR-001..007`)

#### Scenario: Provider timeout mid-operation
- **WHEN** the provider times out during an operation
- **THEN** the operation reaches Failed with a plain-language explanation and suggested next step in the main surface, and the session history remains intact
