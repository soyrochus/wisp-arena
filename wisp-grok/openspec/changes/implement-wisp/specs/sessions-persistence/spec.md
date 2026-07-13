## ADDED Requirements

### Requirement: Persistent WISP-owned sessions
WISP SHALL own and persist sessions independently of any provider. A session SHALL contain the chronological history of user messages, assistant output, selected resources, artefacts, approvals, tool outcomes, and provider identity used (`WISP-FR-SESSION-001`–`003`).

#### Scenario: Create and persist a session
- **WHEN** the user creates a new session and performs interactions
- **THEN** the full history remains available after application restart even if the provider is unavailable

### Requirement: Session lifecycle operations
WISP SHALL support creation, selection, renaming, deletion, and ordering of sessions. Deletion SHALL require confirmation for non-empty sessions (`WISP-FR-SESSION-004`–`007`).

#### Scenario: Rename a session
- **WHEN** the user renames an existing session
- **THEN** the new title is persisted and visible on next launch

### Requirement: Last workspace and session restoration
On startup WISP SHOULD attempt to restore the last active workspace and session. If the prior workspace is unavailable, WISP SHALL explain the situation and remain usable (`WISP-FR-APP-002`–`003`).

#### Scenario: Previous workspace missing
- **WHEN** WISP starts and the recorded workspace no longer exists
- **THEN** WISP shows a clear message and allows the user to select a new workspace without losing other sessions

### Requirement: Provider continuation references
WISP MAY store an opaque provider continuation reference per operation, but the WISP session history SHALL remain the canonical record and SHALL be readable without the provider (`WISP-FR-SESSION-008`, `WISP-TS-PERS-001`).

#### Scenario: Resume after provider loss
- **WHEN** a session that previously used Copilot is opened without Copilot credentials
- **THEN** the complete WISP-visible history (messages, artefacts, approvals) is still displayed

### Requirement: Atomic and recoverable storage
Session and settings storage SHALL use atomic replacement for single documents and append-only JSONL for history. WISP SHALL tolerate and report only a trailing incomplete record on crash; other sessions SHALL remain usable (`WISP-TS-PERS-001`–`002`).

#### Scenario: Recover after crash during write
- **WHEN** a session file is left with an incomplete final record after an abrupt exit
- **THEN** WISP loads prior complete records and reports the truncation; the session remains usable

### Requirement: No workspace pollution
WISP SHALL NOT create, modify, or delete any files or directories inside a selected workspace merely by opening the workspace, browsing, or restoring state (`WISP-FR-WS-004`, `WISP-SEC-002`).

#### Scenario: Open workspace leaves it pristine
- **WHEN** the user opens a workspace and later closes WISP without performing any approved writes
- **THEN** the workspace directory tree is byte-for-byte unchanged
