# activity-transparency

Activity journal and operational transparency. Covers `WISP-FR-ACT-*`, `WISP-SEC-DATA-*`, `WISP-TS-OBS-*`, tech spec §22.

## ADDED Requirements

### Requirement: Activity journal content
The Activity panel SHALL record meaningful, time-ordered entries for provider connection and authentication state, operation start/completion, file reads and writes, tool requests and results, approval requests and decisions, warnings and errors, operation timing, and usage information when reported. Entries identify their session and operation where relevant, are categorised (application, provider, workspace, tool, approval, interaction, persistence, security, diagnostic), and security-relevant actions are distinguishable from informational ones. (`WISP-FR-ACT-001..003`, functional definition §18.1)

#### Scenario: Activity transparency (AC-011)
- **WHEN** an operation reads two files and writes one approved output, and the user expands the Activity panel
- **THEN** the panel shows the reads, approval decision, write result, provider, and timing in chronological order

### Requirement: Activity detail and readability
Entries SHALL be expandable to technical details, but raw provider logs MUST NOT be the only representation of an important event; user-visible activity derives from normalised, provider-neutral records. The Activity panel MUST NOT be required to complete an ordinary operation. (`WISP-FR-ACT-004`, `WISP-FR-ACT-005`, `WISP-TS-UI-002`)

#### Scenario: Expandable entry
- **WHEN** the user expands a tool activity entry
- **THEN** technical details appear, while the collapsed summary was already understandable in plain language

### Requirement: Redaction and reasoning boundary
Secret values MUST be redacted from the Activity panel and all logs; no complete credential, authorisation header, or token may appear anywhere. Hidden provider reasoning MUST NOT be described as an audited fact, logged, or persisted; the journal records observable events only. Full file contents are not logged by default. (`WISP-FR-ACT-006`, `WISP-FR-ACT-007`, `WISP-SEC-DATA-007`, `WISP-TS-SEC-005`, `WISP-TS-OBS-001`, `WISP-TS-OBS-002`)

#### Scenario: No secrets in activity
- **WHEN** provider authentication succeeds using a token
- **THEN** the activity entry records the authentication event without any token content

### Requirement: Data disclosure visibility
The user SHALL be able to inspect which resources were read during an operation. WISP SHALL distinguish resources explicitly selected as context, resources read locally by tools, and content sent to the remote provider — and MUST NOT claim only selected files are disclosed when the provider can browse wider, nor that a workspace is entirely uploaded. When the active provider is remote, provider details SHALL identify it as remote/cloud-backed with a concise explanation of the data categories that may be sent. (`WISP-SEC-DATA-001..006`)

#### Scenario: Inspect reads after an operation
- **WHEN** an operation used tools to read files beyond the explicit selection
- **THEN** the Activity panel shows exactly which resources were read

### Requirement: Structured local logging
WISP SHALL use structured `tracing` logging with rolling local files, bounded retention, correlation IDs, a redaction layer, and safely captured provider stdout/stderr. Remote telemetry export is disabled by default and requires explicit administrator configuration; users or administrators SHOULD be able to clear local session and activity data. (`WISP-SEC-DATA-008`, `WISP-SEC-DATA-009`, tech spec §22.2, §13.21)

#### Scenario: Logs stay local and bounded
- **WHEN** WISP runs with default configuration
- **THEN** logs are written locally with bounded retention and nothing is exported remotely
