# persistence-and-settings

Local persistence, settings, credentials, and corruption recovery. Covers `WISP-FR-PERS-*`, `WISP-QA-PERS-*`, `WISP-FR-SET-*`, `WISP-SEC-CRED-*`, `WISP-TS-PERS-*`, tech spec §18–§19.

## ADDED Requirements

### Requirement: Storage location and layout
All WISP state SHALL live in the platform-appropriate user data directory (resolved through a platform directory abstraction), organised as config (`settings.json`), app state, per-workspace/per-session records (`session.json`, `messages.jsonl`, `artefacts/`, `activity.jsonl`, `provider.json`), cache (previews, Copilot CLI), and logs. Nothing is written into the selected workspace by opening it. (`WISP-FR-PERS-006`, `WISP-FR-PERS-007`, tech spec §18.1)

#### Scenario: State lives outside the workspace
- **WHEN** sessions and preferences are saved during use
- **THEN** all files are written under the application data directory, and the open workspace gains no WISP files

### Requirement: What persists
Completed user and assistant messages, relevant artefacts (or reproducible representations), approval decisions, and consequential tool outcomes SHALL persist across restarts; the active workspace and most recent session SHOULD be restored on startup. Approval results and consequential tool outcomes SHALL be persisted before an operation is reported fully completed where practical. (`WISP-FR-PERS-001..004`, `WISP-TS-PERS-002`)

#### Scenario: Session persistence (AC-012)
- **WHEN** WISP is closed normally and reopened after a session containing messages, artefacts, and an approval decision
- **THEN** the session and its visible history are restored, and loss of provider continuation data does not erase the record

### Requirement: Write strategy and durability
Metadata JSON SHALL use atomic replace; message and activity histories are append-only with flush and recovery rules where a partial trailing record is ignored and reported; mutations are serialised per session; every stored file carries a mandatory schema version. A persistence failure MUST NOT cause an approved workspace write to be silently repeated. (`WISP-TS-PERS-001`, tech spec §18.3)

#### Scenario: Torn append recovered
- **WHEN** the last line of `messages.jsonl` is a partial record after a crash
- **THEN** the session loads with all complete records, and the partial record is reported, not silently lost with the rest of the file

### Requirement: Corruption isolation and migration
Failure to load one damaged session MUST NOT prevent opening other sessions or workspaces; unreadable state SHALL be reported without silently discarding history; an incompatible future format requires explicit migration or a clear compatibility error. (`WISP-QA-PERS-001..003`)

#### Scenario: Corrupt session isolated (WISP-TS-AC-PERS-002)
- **WHEN** one session file is corrupt at startup
- **THEN** other sessions and workspaces remain available and the damaged session is identified to the user

### Requirement: User preferences
WISP SHALL persist user preferences across restarts — appearance (light/dark/system), default panel visibility, recent provider and model, hidden resource patterns, activity-detail level, preview limits, and provider configuration — editable through the graphical interface for ordinary users, with advanced configuration clearly separated. (`WISP-FR-SET-001..003`, tech spec §19)

#### Scenario: Preferences survive restart
- **WHEN** the user changes theme and panel defaults and restarts WISP
- **THEN** the chosen preferences are in effect at startup

### Requirement: Credential handling
Credentials MUST NOT be stored in workspace files or serialised into settings JSON, MUST NOT be displayed after entry, and SHOULD live in the operating-system credential facility when persistence is needed. Secret fields appear in the UI only as presence/status. The provider continuation file contains no token. (`WISP-SEC-CRED-001..003`, tech spec §18.4, §19)

#### Scenario: No token in JSON state
- **WHEN** WISP persists settings and provider continuation data after an authenticated session
- **THEN** no stored JSON file contains the token or any credential material
