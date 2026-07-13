## ADDED Requirements

### Requirement: Approval Broker
All approval requests SHALL be routed through a WISP-owned Approval Broker. Approvals SHALL be presented in the central interaction surface and SHALL support reject, allow-once, and allow-for-session scopes (`WISP-FR-APPROVAL-001`–`004`, `WISP-TS-APP-001`).

#### Scenario: Present approval centrally
- **WHEN** a write or other consequential action requires approval
- **THEN** an approval artefact appears in the main history with clear scope choices

### Requirement: Exact-action fingerprinting
Every approval SHALL be bound to an immutable fingerprint of the action (operation, tool, target, proposal digest or arguments, policy version). A changed action SHALL invalidate prior approvals (`WISP-TS-APP-002`, `WISP-FR-APPROVAL-005`).

#### Scenario: Stale proposal after edit
- **WHEN** the proposed content or target changes after the user saw the approval card but before execution
- **THEN** the old approval is rejected and a fresh proposal must be reviewed

### Requirement: Structured elicitation (forms)
Interaction requests for structured input SHALL use validated form artefacts. WISP SHALL support a safe R1 JSON Schema subset and SHALL return either validated data or explicit cancellation (`WISP-FR-INT-001`–`003`).

#### Scenario: Complete a form interaction
- **WHEN** the agent requests a supported form and the user submits valid values
- **THEN** the structured result is delivered to the operation and a human-readable record is kept

### Requirement: Invalidation on termination
Pending approvals and interaction requests SHALL be automatically invalidated when their owning operation reaches a terminal state (success, error, or cancelled) (`WISP-FR-APPROVAL-006`).

#### Scenario: Cancel clears pending approvals
- **WHEN** the user cancels an operation that has outstanding approvals
- **THEN** the approvals are cleared and no further execution occurs

### Requirement: Correlation and audit
Every approval and interaction decision SHALL be correlated to its originating session, operation, and provider, and SHALL be recorded in the durable activity journal (`WISP-FR-ACT-003`).

#### Scenario: Inspect approval history
- **WHEN** the user examines the Activity panel or session history
- **THEN** the approval decision, scope, and outcome are visible with correlation identifiers
