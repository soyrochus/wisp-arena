# session-management

WISP-owned persistent sessions: lifecycle, ownership, and recorded state. Covers `WISP-FR-SES-*` and related persistence-facing behaviour.

## ADDED Requirements

### Requirement: Session lifecycle
The user SHALL be able to create a new session in the active workspace, switch between the workspace's sessions, rename a session, and delete a session after confirmation. Sessions SHALL persist across restarts and SHALL be ordered by recent activity by default. (`WISP-FR-SES-001..006`)

#### Scenario: Create and switch
- **WHEN** the user creates a second session and switches back to the first
- **THEN** each session shows its own history and the header shows the active session title

#### Scenario: Delete requires confirmation
- **WHEN** the user deletes a session
- **THEN** WISP asks for confirmation before removing it, and the session disappears from the list only after confirmation

### Requirement: WISP owns the canonical session record
The WISP session history SHALL remain available even when the original provider is unavailable. Provider-specific session identifiers MUST NOT be the primary session identity in the interface; they are stored only as opaque `ProviderSessionRef` continuation data whose loss MUST NOT erase WISP history. (`WISP-FR-SES-007`, `WISP-FR-SES-008`, `WISP-FR-PERS-005`, `WISP-TS-ARCH-010`, `WISP-TS-COP-013`)

#### Scenario: Provider gone, history readable (AC-009 part)
- **WHEN** the provider that produced a session is unavailable at startup
- **THEN** the session's full visible history opens normally

#### Scenario: Lost continuation reference
- **WHEN** the stored provider session reference is invalid or missing
- **THEN** WISP history is intact and a new provider session can be started from the visible record

### Requirement: Sessions record provider, model, and interaction state
A session SHALL record the provider and model used for each agent operation when available, and SHALL retain user and assistant messages, selected-resource context, produced artefacts, approval requests and decisions, operation terminal states, meaningful activity, and user-visible errors. Transient UI details such as scroll position are optional. (`WISP-FR-SES-009`, functional definition §12.3)

#### Scenario: Operation provenance
- **WHEN** an operation completes against a specific provider and model
- **THEN** the session records that provider and model identity with the operation
