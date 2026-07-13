## ADDED Requirements

### Requirement: User settings surface
WISP SHALL provide an ordinary-user settings surface for provider and model configuration, appearance, and privacy-related choices. Technical provider internals SHALL be hidden by default (`WISP-FR-SET-001`–`002`).

#### Scenario: Open settings
- **WHEN** the user opens settings from the header
- **THEN** controls for theme, provider selection, and disclosures are presented in plain language

### Requirement: Credential handling
Credentials for providers SHALL be obtained from the platform credential store or the provider's own CLI login state. WISP SHALL NOT store raw tokens or secrets inside its own files (`WISP-SEC-005`–`006`, `WISP-TS-PERS-003`).

#### Scenario: Use existing Copilot login
- **WHEN** the user has previously logged in via the Copilot CLI
- **THEN** WISP can use that identity without ever writing the token into a WISP configuration file

### Requirement: Remote processing disclosure
WISP SHALL clearly indicate when a remote provider is active and that content may leave the local machine. The disclosure SHALL be visible in the header or status (`WISP-FR-SET-003`, `WISP-SEC-007`).

#### Scenario: Remote provider active
- **WHEN** Copilot is the active provider
- **THEN** the UI indicates that processing occurs remotely and the user is aware before sending sensitive material

### Requirement: Theme persistence and immediate effect
Theme selection SHALL take effect immediately and SHALL be persisted across restarts (`WISP-FR-UI-011`–`012`).

#### Scenario: Theme survives restart
- **WHEN** the user selects dark mode and restarts WISP
- **THEN** the application opens in dark mode

### Requirement: Privacy and data control
WISP SHALL expose clear actions to clear local sessions, activity, and preferences. Clearing SHALL never affect the contents of the selected workspace (`WISP-FR-SET-004`, `WISP-FR-PRIV-001`).

#### Scenario: Clear local data
- **WHEN** the user chooses to clear WISP data
- **THEN** WISP-owned files (sessions, activity, settings) are removed while the workspace directory is left exactly as the user left it
