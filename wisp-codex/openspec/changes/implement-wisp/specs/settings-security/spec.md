## ADDED Requirements

### Requirement: Graphical ordinary-user settings
WISP SHALL provide graphical settings for appearance, default panel visibility, recent provider/model, hidden resource patterns, activity detail, and approved provider configuration. Advanced files or environment variables SHALL be explicitly identified as administration rather than required ordinary usage (`WISP-FR-SET-001`–`003`).

#### Scenario: Change a preference
- **WHEN** the user changes a normal preference through Settings
- **THEN** WISP applies it where applicable and restores it after restart without requiring raw file editing

### Requirement: Secure credential sourcing
Persistent credentials SHALL come only from an existing authenticated Copilot CLI identity, an operating-system or equivalent approved secure store, or managed/development environment input. WISP SHALL NOT write credentials to workspace, session, provider, or settings files and SHALL not redisplay complete values (`WISP-SEC-CRED-001`–`003`).

#### Scenario: Configure provider authentication
- **WHEN** WISP uses an approved stored credential source
- **THEN** Settings shows only authentication identity or presence/status and no complete secret is serialized into WISP data

### Requirement: Explicit local and remote identity
WISP SHALL distinguish the native local application and its workspace mediation from remote/cloud-backed provider inference. Provider details SHALL identify the active account when available and explain categories of data that may be sent without claiming offline inference (`WISP-SEC-DATA-004`–`006`).

#### Scenario: Select GitHub Copilot
- **WHEN** GitHub Copilot is the active provider
- **THEN** provider details identify it as remote/cloud-backed, show the active account identity when available, and summarize potentially disclosed data categories

### Requirement: Provider capability disclosure
WISP SHALL disclose whether the active provider or enabled tools can browse beyond explicitly attached resources and SHALL distinguish workspace visibility, local reads, and remote disclosure in both explanatory UI and Activity (`WISP-SEC-DATA-001`–`003`).

#### Scenario: Explain workspace tool access
- **WHEN** the active provider can request WISP resource tools
- **THEN** the UI does not claim that only composer-selected files may be read and points to Activity for actual access records

### Requirement: Untrusted provider data validation
All provider-originated events, paths, tool arguments, schemas, artefacts, URLs, diagnostics, and identifiers SHALL be treated as untrusted and validated before entering trusted domain state, rendering, execution, or persistence (`WISP-TS-SEC-001`–`003`).

#### Scenario: Provider supplies unknown control event
- **WHEN** the adapter receives an unmapped event that resembles an instruction
- **THEN** WISP does not alter core state or execute it and records only a redacted diagnostic

### Requirement: Minimized provider process environment
The managed Copilot child process SHALL receive a reviewed allowlist of platform essentials and selected Copilot authentication configuration rather than the full parent environment. Secrets belonging to unrelated model, cloud, or application services SHALL be excluded (`WISP-TS-COP-003`, `WISP-TS-SEC-004`).

#### Scenario: Parent environment contains unrelated secrets
- **WHEN** WISP launches the Copilot CLI from a process containing unrelated API keys
- **THEN** those keys are absent from the child environment

### Requirement: Explicit external navigation
Provider-generated URLs and rendered links SHALL never open automatically. WISP SHALL require an ordinary explicit user action and SHALL present enough destination information to make the action understandable (`WISP-TS-SEC-006`).

#### Scenario: Provider returns an external link
- **WHEN** a response contains a clickable HTTPS URL
- **THEN** WISP waits for an explicit user action before asking the operating system to open it

### Requirement: Safe failure and fail-closed policy
If WISP cannot safely interpret an approval, path, schema, artefact, provider event, or credential-bearing error, it SHALL reject or safely fall back rather than infer intent. A provider failure SHALL not corrupt the workspace or make canonical history unreadable (`WISP-FR-ERR-005`–`007`, `012`).

#### Scenario: Ambiguous consequential request
- **WHEN** a provider request does not unambiguously identify the proposed action or target
- **THEN** WISP rejects it, reports a safe explanation, and executes nothing

### Requirement: No prohibited execution surfaces
R1 SHALL NOT expose unrestricted shell/process tools, browser automation, arbitrary runtime plug-ins, provider-generated executable UI, internal HTTP services, Copilot Canvas UI, provider memory, or infinite sessions.

#### Scenario: Provider emits executable UI content
- **WHEN** output contains script, HTML application code, or a request to install a renderer
- **THEN** WISP treats it as inert text or unsupported content and does not execute or install it

