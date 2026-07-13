## ADDED Requirements

### Requirement: WISP-owned Tool Broker
Every provider-requested local action SHALL pass through the Tool Broker, which owns tool registration, typed argument validation, permission policy, approval creation, execution dispatch, structured results, idempotency, cancellation, and activity (`WISP-SEC-TOOL-001`–`004`, `WISP-TS-ARCH-007`–`009`). The UI and provider adapter SHALL NOT execute local actions directly.

#### Scenario: Provider requests a local read
- **WHEN** a provider emits a valid read-tool request
- **THEN** the adapter forwards it to the Tool Broker, which validates policy and path before invoking the Workspace Gateway

### Requirement: Typed initial tool surface
R1 SHALL register only WISP-defined typed list-resources, read-resource, search-resource-name/path, propose-write, and apply-exact-approved-write operations. Schemas SHALL be generated from or validated against typed Rust structures, and the provider SHALL receive structured success or error values rather than panics or arbitrary host strings (`WISP-TS-COP-025`–`027`).

#### Scenario: Tool arguments violate schema
- **WHEN** a provider supplies a missing, mistyped, oversized, or unknown required tool argument
- **THEN** validation rejects the request before execution and returns a structured safe error

### Requirement: Concurrency-safe session filesystem delegation
Copilot filesystem callbacks SHALL use a host-supplied, concurrency-safe `SessionFsProvider` that delegates to the Workspace Gateway and the same tool/approval policy as explicit WISP tools. The adapter SHALL NOT perform unrestricted provider-originated `std::fs` access (`WISP-TS-COP-022`–`024`).

#### Scenario: Session filesystem write arrives
- **WHEN** Copilot requests a write through session filesystem delegation
- **THEN** WISP applies the same path validation, proposal, approval, stale-target, and activity rules as an explicit write tool

### Requirement: Tool lifecycle and exactly-once execution
Each tool call SHALL transition through requested, validating, optional waiting-for-approval, executing, and exactly one completed, denied, cancelled, or failed state. A repeated provider tool-call ID SHALL NOT execute more than once, and same-target writes SHALL be serialized (`WISP-TS-TOOL-001`–`002`).

#### Scenario: Duplicate tool callback
- **WHEN** the adapter receives the same provider tool-call ID more than once
- **THEN** WISP returns or reports the established result without repeating the local action

#### Scenario: Operation terminates before execution
- **WHEN** an operation is cancelled while its tool waits for approval
- **THEN** the tool reaches `Cancelled`, no execution occurs, and a later approval response is rejected

### Requirement: Conservative R1 tool policy
Within the canonical workspace, ordinary directory listing, bounded supported-text reading, and name/path search SHALL be permitted by default; proposed write SHALL be non-mutating; applying a write SHALL require exact approval. Binary disclosure requires explicit context or approval. Delete, move, process execution, generic network access, and outside-workspace access SHALL not be exposed in R1.

#### Scenario: Provider requests an unavailable command tool
- **WHEN** a provider attempts to call a generic process or shell capability
- **THEN** WISP reports the capability as unavailable and launches no process

#### Scenario: Read selected text context
- **WHEN** the provider requests a bounded supported-text file explicitly selected by the user
- **THEN** WISP may read it after boundary validation and records the read and disclosure outcome

### Requirement: Immutable write proposal
Proposing a write SHALL produce a stable file-change artefact containing the exact target, proposed content digest, base identity/hash when available, and policy version without modifying the workspace. Any material proposal change SHALL create a new proposal and approval (`WISP-FR-ART-FILE-002`–`004`, `WISP-SEC-APP-010`–`011`).

#### Scenario: Propose a new file
- **WHEN** a provider proposes `reports/summary.md` with specific content
- **THEN** WISP creates a reviewable immutable proposal and leaves that path absent until the exact proposal is approved and applied

### Requirement: Atomic approved mutation
An approved create or replacement SHALL revalidate approval fingerprint, operation state, target identity, and canonical workspace containment immediately before writing. It SHALL use same-directory temporary output and platform-safe atomic replacement where possible, and SHALL fail without partial target mutation when safe replacement cannot be completed (`WISP-TS-SEC-008`).

#### Scenario: Apply an unchanged approved write
- **WHEN** target, content, policy, workspace boundary, and operation still match an `AllowOnce` decision
- **THEN** WISP atomically applies that exact content once and records the result

#### Scenario: Symlink introduced after approval
- **WHEN** a target is changed into an outside-workspace symlink after approval but before execution
- **THEN** final canonical validation rejects the write and no outside resource changes

### Requirement: Visible structured tool outcomes
Consequential tool requests, approvals, execution states, and results SHALL appear as correlated Activity entries, while failures affecting the operation SHALL also appear in central history. Low-level redacted diagnostics MAY remain Activity-only (`WISP-FR-TOOL-001`–`003`).

#### Scenario: Approved write fails for disk space
- **WHEN** an approved atomic write cannot complete because storage is insufficient
- **THEN** WISP records the failed tool state in Activity and presents an understandable operation error and next action centrally

