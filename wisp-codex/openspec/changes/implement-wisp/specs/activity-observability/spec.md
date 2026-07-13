## ADDED Requirements

### Requirement: Normalized chronological activity
WISP SHALL maintain timestamped normalized entries for application, provider, workspace, tool, approval, interaction, persistence, security, and diagnostic events. Entries SHALL be chronological and correlate session, operation, provider, severity, and security relevance where applicable (`WISP-FR-ACT-001`–`003`).

#### Scenario: Inspect an operation timeline
- **WHEN** an operation reads two files and performs one approved write
- **THEN** Activity chronologically correlates operation start, reads, approval, write result, timing, and completion

### Requirement: Useful expandable user-facing entries
Important events SHALL have provider-neutral summaries rather than raw logs alone. Technical details MAY be expandable, and security-relevant actions SHALL be distinguishable from informational entries without relying on color alone (`WISP-FR-ACT-003`–`005`).

#### Scenario: Expand a provider error
- **WHEN** a normalized provider failure appears in Activity
- **THEN** its plain summary is visible and optional redacted diagnostics can be expanded

### Requirement: Resource access and disclosure visibility
Activity SHALL distinguish resources explicitly selected, resources read locally by tools, and content sent to a remote provider. The user SHALL be able to inspect which resources were read, and WISP SHALL NOT claim the entire workspace was uploaded or that only selected files can be browsed when wider tools are enabled (`WISP-SEC-DATA-001`–`003`).

#### Scenario: Tool reads an unselected resource
- **WHEN** an allowed provider tool reads a workspace resource that was not explicit message context
- **THEN** Activity identifies that local read and any remote disclosure without relabeling it as user-selected context

### Requirement: Secret and payload redaction
Activity and diagnostics SHALL redact complete credentials, authorization headers, and configured secret forms. Full file contents SHALL not be logged by default, and user-facing failures SHALL avoid unnecessary unrestricted internal paths (`WISP-FR-ACT-006`, `WISP-SEC-DATA-007`, `WISP-TS-SEC-005`, `WISP-TS-OBS-002`).

#### Scenario: Provider error contains a token
- **WHEN** a raw error embeds a credential-like value
- **THEN** every activity, log, and user-visible representation replaces it with a redacted form before storage or display

### Requirement: No hidden reasoning record
Activity and logs SHALL contain observable operations and intentionally exposed messages only. Hidden provider reasoning SHALL not be recorded, displayed, or described as audited fact (`WISP-FR-ACT-007`, `WISP-TS-OBS-001`).

#### Scenario: Reasoning event reaches observability pipeline
- **WHEN** the adapter detects a provider reasoning event
- **THEN** its content is discarded before the Activity and logging APIs

### Requirement: Structured bounded diagnostic logs
WISP SHALL use structured local logging with session/operation correlation, a redaction layer, safe provider stdout/stderr capture, rolling files, and bounded retention. Remote telemetry export SHALL be disabled by default and, if administratively enabled, SHALL exclude credentials, file contents, and reasoning (`WISP-TS-COP-036`, telemetry requirements, `WISP-TS-OBS-001`–`003`).

#### Scenario: Log retention limit is reached
- **WHEN** diagnostic logs exceed the configured file count or size budget
- **THEN** WISP removes or rotates the oldest diagnostic logs without deleting durable session activity

### Requirement: Durable consequential events
Security-relevant approvals, decisions, writes, and their outcomes SHALL be persisted in the session activity history before full operation completion where practical, independently from rolling diagnostics (`WISP-TS-OBS-003`).

#### Scenario: Restart after an approved write
- **WHEN** WISP restarts after a completed approved mutation
- **THEN** the session still shows the approval decision and exact write outcome even if diagnostic logs rotated

### Requirement: Provider and usage transparency
Activity SHALL record provider connection/authentication state, session creation or resumption, prompt submission, tool lifecycle, operation timing, warnings/errors, and provider-reported usage when available, while clearly treating missing usage as an unsupported provider capability.

#### Scenario: Provider reports usage
- **WHEN** a provider emits a valid correlated usage report
- **THEN** WISP records the provider-supplied usage and timing without presenting it as independently measured precision

