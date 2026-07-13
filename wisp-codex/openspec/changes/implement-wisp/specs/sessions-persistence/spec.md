## ADDED Requirements

### Requirement: Workspace-scoped session lifecycle
Within an active workspace, the user SHALL create, select, rename, and delete WISP sessions, with confirmation before deletion. Sessions SHALL persist across restarts and default to recent-activity ordering (`WISP-FR-SES-001`–`006`).

#### Scenario: Manage sessions
- **WHEN** the user creates and renames a session, switches away, and returns
- **THEN** the renamed session and its history remain available and ordered by recent activity

#### Scenario: Delete a session
- **WHEN** the user requests session deletion
- **THEN** WISP deletes it only after explicit confirmation

### Requirement: Canonical provider-independent history
WISP SHALL own the canonical visible record of messages, explicit context, artefacts, approvals, terminal operation states, provider/model identity, activity, and visible errors. Provider-specific session IDs SHALL remain opaque continuation references and SHALL NOT replace WISP session identity (`WISP-FR-SES-007`–`009`, `WISP-TS-ARCH-010`).

#### Scenario: Read history without the provider
- **WHEN** the original provider and its continuation state are unavailable
- **THEN** the complete persisted WISP-visible session history remains readable

### Requirement: Versioned application-data storage
WISP SHALL store settings, app state, sessions, artefacts, cache, and logs in platform-appropriate application locations outside selected workspaces. Durable records SHALL carry schema versions; provider records SHALL contain no credential (`WISP-FR-PERS-001`–`007`).

#### Scenario: Open a workspace and persist a session
- **WHEN** WISP saves session history for an active workspace
- **THEN** the records are written under WISP application data and the selected workspace receives no hidden WISP metadata

### Requirement: Serialized crash-tolerant writes
Metadata SHALL use atomic replacement; append histories SHALL be serialized per session, flushed with defined recovery, and identified by stable IDs. Approval results and consequential tool outcomes SHALL be persisted before an operation is reported fully completed where practical, and a persistence failure SHALL NOT silently repeat an approved workspace write (`WISP-TS-PERS-001`–`002`).

#### Scenario: Recover incomplete append
- **WHEN** startup encounters an incomplete trailing JSONL record after a crash
- **THEN** WISP ignores and reports only that record while preserving all prior complete entries

#### Scenario: Persistence fails after a write
- **WHEN** an approved workspace write succeeds but persistence of its result fails
- **THEN** WISP reports uncertain persistence and does not automatically execute the write again

### Requirement: Startup continuity
On subsequent launch, WISP SHALL attempt to restore the last workspace and session, retain ordinary-shutdown preferences and completed history, and allow local history access even if provider resumption fails (`WISP-FR-APP-002`–`005`, `WISP-FR-PERS-004`–`005`).

#### Scenario: Provider resume fails
- **WHEN** WISP restores a session but its provider continuation cannot resume
- **THEN** visible WISP history opens unchanged and the user may start a new provider continuation

### Requirement: Isolated corruption and explicit migration
A damaged session SHALL NOT prevent other sessions or workspaces from opening. WISP SHALL report unreadable state without silently discarding history, and incompatible schema changes SHALL require an explicit migration or clear compatibility error (`WISP-QA-PERS-001`–`003`).

#### Scenario: One session is corrupt
- **WHEN** WISP cannot decode one stored session
- **THEN** it identifies that session while all other valid sessions and workspaces remain available

#### Scenario: Stored schema is newer
- **WHEN** the application encounters an unsupported future schema version
- **THEN** it presents a compatibility error and does not rewrite or discard that state

### Requirement: Provider continuation metadata
WISP SHALL persist provider ID, exact SDK version, exact model used when known, opaque provider session reference, and update time separately from canonical history, without parsing the opaque ID or storing a token (`WISP-TS-COP-011`, `013`).

#### Scenario: Persist a Copilot continuation
- **WHEN** a Copilot operation establishes a resumable provider session
- **THEN** WISP stores only the opaque provider reference and diagnostic identity needed for resumption, never credentials

### Requirement: User-controlled local retention
The user or administrator SHALL have a supported way to clear local session and activity data, and diagnostic logs SHALL use bounded retention without affecting workspace files (`WISP-SEC-DATA-008`–`009`).

#### Scenario: Clear a local session
- **WHEN** the user confirms clearing a selected WISP session
- **THEN** its WISP-owned local records are removed without deleting resources from the associated workspace

