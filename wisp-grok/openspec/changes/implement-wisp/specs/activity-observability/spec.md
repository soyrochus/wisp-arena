## ADDED Requirements

### Requirement: Activity journal
WISP SHALL maintain a chronological, user-inspectable activity journal containing provider state changes, resource access, tool invocations, approvals, interaction outcomes, warnings, and errors (`WISP-FR-ACT-001`–`002`).

#### Scenario: View recent activity
- **WHEN** the user expands the Activity panel
- **THEN** a time-ordered list of significant events for the current session and workspace is visible

### Requirement: Redaction and privacy
Activity entries and diagnostic logs SHALL redact or omit secrets, authorization material, full file contents, and provider reasoning. Only safe summaries and identifiers are retained (`WISP-FR-ACT-004`, `WISP-SEC-004`, `WISP-TS-OBS-002`).

#### Scenario: Log a read of sensitive content
- **WHEN** a file containing secrets is read under tool control
- **THEN** the activity entry records the path and outcome but does not embed the file contents

### Requirement: Correlation identifiers
Every activity entry SHALL carry stable correlation identifiers linking it to session, operation, provider, tool call, or approval where applicable (`WISP-FR-ACT-005`).

#### Scenario: Trace an approval outcome
- **WHEN** a user searches or filters activity
- **THEN** entries for a single operation or approval decision are grouped by shared identifiers

### Requirement: Bounded retention and export
Diagnostic logs SHALL be rolling and bounded. Activity that is part of a session SHALL be retained with the session. Users SHALL be able to clear local activity and session data explicitly (`WISP-FR-ACT-006`–`007`).

#### Scenario: Clear history
- **WHEN** the user requests to clear activity or a session
- **THEN** the corresponding local records are removed while the selected workspace remains untouched

### Requirement: No hidden reasoning display
Provider reasoning or chain-of-thought content SHALL NOT be shown in the UI or persisted in WISP state. It MAY contribute only to a generic "working" status (`WISP-FR-ACT-008`, `WISP-TS-COP-019`).

#### Scenario: Provider emits reasoning
- **WHEN** the provider streams hidden reasoning deltas
- **THEN** nothing appears in the interaction history or activity beyond ordinary progress indication
