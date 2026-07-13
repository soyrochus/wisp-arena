# approval-workflow

Approval Broker: presentation, decisions, scoping, and integrity. Covers `WISP-SEC-APP-*`, `WISP-TS-APP-*`, `WISP-TS-ARCH-009`, tech spec §16.

## ADDED Requirements

### Requirement: Approval presentation in the main surface
An approval request SHALL appear in the main interaction surface — never only in the Activity panel — identifying the requested action in plain language, the relevant target (workspace-relative path or command), the requesting provider, and, when available, why the operation requested it. (`WISP-SEC-APP-001..005`, `WISP-FR-UI-009`, `WISP-TS-UI-001`)

#### Scenario: Approve a file write (AC-006)
- **WHEN** an agent requests creation of `reports/summary.md` with no applicable approval
- **THEN** an approval artefact appears in the main surface identifying the target path, provider, and action, and the file is not created before approval

### Requirement: Approval decisions and enforcement
WISP SHALL offer Allow once, Allow for this session (when the action class can be safely scoped), and Reject. The requested action MUST NOT execute before approval. Rejection prevents execution and returns a structured denial to the operation, presented as a normal outcome, not an application failure. The UI presents decisions but MUST NOT execute the approved operation itself. (`WISP-SEC-APP-006`, `WISP-SEC-APP-007`, `WISP-FR-ERR-011`, `WISP-TS-ARCH-009`)

#### Scenario: Reject a file write (AC-007)
- **WHEN** the user rejects a requested file modification
- **THEN** the file is unchanged, the operation receives a structured denial, and the rejection displays as a normal outcome

#### Scenario: Allow once is single-use
- **WHEN** the user chooses Allow once for one write and the provider requests a second write
- **THEN** the second write requires a new approval

### Requirement: Session-scoped approvals
Session-scoped approval SHALL apply only to an explicit policy key (action class and target scope), not to every request from the session, and SHALL expire when the session ends or WISP restarts. Approval caches are owned by WISP, not the provider adapter. (`WISP-SEC-APP-008`, `WISP-TS-APP-003`, `WISP-TS-COP-031`)

#### Scenario: Restart clears session grants
- **WHEN** WISP restarts after an Allow-for-session grant
- **THEN** the next matching request requires a fresh decision

### Requirement: Approval integrity through fingerprinting
Each approval SHALL carry a fingerprint covering the operation, tool name, target, content hash or command arguments, and policy version. An approval for one action MUST NOT be reused for a materially different one; if the action changes while approval is pending, the original request is invalidated and a new approval requested; an approval for one content hash MUST NOT authorise different content; responses are accepted only while the request is pending; cancelled or expired operations invalidate their pending approvals. Uninterpretable approval requests MUST be rejected rather than guessed. (`WISP-SEC-APP-010..012`, `WISP-TS-APP-001`, `WISP-TS-APP-002`, `WISP-FR-ERR-012`)

#### Scenario: Content changed after approval (WISP-TS-AC-APP-002)
- **WHEN** the proposed content or target changes between the user's approval and execution
- **THEN** the approval is invalid and WISP requires a new decision before any mutation

#### Scenario: Stale approval response
- **WHEN** an approval decision arrives for a request that is no longer pending
- **THEN** the decision is ignored and nothing executes

### Requirement: Approval audit trail
The decision, scope, target, provider, and operation of every approval SHALL be recorded in the session activity history, durably persisted for security-relevant write events. (`WISP-SEC-APP-009`, `WISP-TS-OBS-003`)

#### Scenario: Decision recorded
- **WHEN** the user approves a write and it executes
- **THEN** the Activity panel shows the approval decision and the write result, correlated to the operation
