## ADDED Requirements

### Requirement: Tool Broker
All tool invocations requested by a provider SHALL be mediated by a WISP-owned Tool Broker that performs validation, policy enforcement, approval correlation, execution, and activity recording (`WISP-TS-TOOL-001`–`002`).

#### Scenario: Tool request routed through broker
- **WHEN** the provider requests a tool
- **THEN** the request passes through the broker; direct provider access to the filesystem is never granted

### Requirement: R1 read and list tools
WISP SHALL expose exactly the R1 tool set for listing resources, reading text resources, and searching by name or path. Binary content disclosure SHALL require explicit prior context or approval (`WISP-FR-TOOL-001`–`004`, `WISP-TS-COP-026`).

#### Scenario: List and read inside workspace
- **WHEN** the agent requests a directory listing or text file read inside the workspace
- **THEN** the operation succeeds and the result is returned together with an activity record

### Requirement: Propose-write tool
The `wisp_propose_write` tool SHALL create an immutable file-change artefact (target, proposed content, base identity when known, digest) and SHALL NOT mutate the filesystem (`WISP-FR-TOOL-005`, `WISP-TS-TOOL-003`).

#### Scenario: Propose a change
- **WHEN** the agent requests a write
- **THEN** a proposal artefact appears for review; no file is modified until explicit approval and apply

### Requirement: Apply approved write
The `wisp_apply_approved_write` tool SHALL apply exactly the previously approved proposal after re-validating the current target state. A changed proposal or target SHALL invalidate the approval (`WISP-FR-TOOL-006`, `WISP-TS-APP-002`).

#### Scenario: Apply after approval
- **WHEN** the user approves a write proposal and the target is unchanged
- **THEN** the file is mutated atomically and the outcome is recorded

### Requirement: No destructive or outside tools in R1
Delete, move, process execution, network, and any access outside the active workspace SHALL NOT be exposed as tools in R1 (`WISP-FR-TOOL-007`, `WISP-SEC-003`).

#### Scenario: Reject forbidden tool
- **WHEN** the provider attempts to use a non-R1 tool or a path outside the workspace
- **THEN** the request is refused before execution and recorded in activity

### Requirement: Workspace path policy
Every tool argument path SHALL be validated against the canonical workspace boundary after symlink resolution. Violations SHALL produce typed errors and activity entries (`WISP-TS-WS-001`–`003`).

#### Scenario: Symlink escape attempt
- **WHEN** a symlink inside the workspace points outside and is followed by a tool request
- **THEN** the canonical check rejects the operation
