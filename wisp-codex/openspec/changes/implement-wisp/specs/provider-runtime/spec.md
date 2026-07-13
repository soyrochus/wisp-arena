## ADDED Requirements

### Requirement: Provider-neutral application contract
The application SHALL depend only on WISP provider identities, capabilities, sessions, events, and typed errors. GitHub Copilot SDK types SHALL NOT appear in domain, application, workspace, persistence, tool, or UI public contracts, and future adapters SHALL not require those contracts to change (`WISP-TS-ARCH-001`, `004`, `006`).

#### Scenario: Inspect dependency boundaries
- **WHEN** Cargo metadata and public interfaces are checked
- **THEN** only the Copilot adapter exposes an SDK dependency and the application consumes provider-neutral WISP types

### Requirement: Deterministic mock provider
WISP SHALL include a no-network, no-credential mock implementation of the same provider contract. It SHALL deterministically support streamed success, delay, cancellation, failure, approval, form, tool, unsupported or malformed output, and late-event scenarios (`WISP-FR-APP-001`, `WISP-TS-ARCH-005`, `WISP-TS-TEST-001`).

#### Scenario: Use WISP without Copilot
- **WHEN** the user selects the mock provider and sends a message
- **THEN** WISP completes the configured scenario without creating a Copilot client or CLI process

### Requirement: Confined Copilot client
The real adapter SHALL exact-pin GitHub Copilot SDK 1.0.6, use the SDK-managed bundled CLI and standard I/O, select `ClientMode::Empty`, use WISP-controlled runtime/cache directories, minimize the child environment, and disable remote sessions, memory, infinite sessions, Canvas, and remote telemetry export by default (`WISP-TS-COP-001`–`004`, `037`–`038`).

#### Scenario: Start the Copilot adapter
- **WHEN** Copilot is started in production configuration
- **THEN** diagnostics show `ClientMode::Empty`, exact SDK/CLI versions, a bundled or explicitly administered CLI, and only intentionally enabled WISP capabilities

#### Scenario: Reject ambient provider capability
- **WHEN** an executable named `copilot` exists only through ordinary PATH lookup
- **THEN** WISP does not select it in place of the bundled or explicitly configured CLI

### Requirement: Safe Copilot authentication
Authentication SHALL prefer an existing logged-in Copilot CLI identity, then an approved secure credential mechanism, then development environment credentials. WISP SHALL expose `AuthenticationRequired` without tight restart loops and SHALL never store or display complete tokens in workspace, session, settings, logs, or activity (`WISP-FR-PROV-007`–`010`, `WISP-TS-COP-005`–`008`).

#### Scenario: Authentication is unavailable
- **WHEN** Copilot starts without usable credentials
- **THEN** WISP reports authentication required in ordinary language, keeps local/mock functions usable, and does not repeatedly restart the CLI

### Requirement: Cancellable startup and health
Copilot startup and health checks SHALL be asynchronous, bounded by configured timeouts, cancellable during shutdown, and isolated from native-window startup. Failure SHALL leave the workspace browser, stored sessions, and mock provider usable (`WISP-TS-COP-009`–`010`, `WISP-TS-PKG-001`).

#### Scenario: Copilot startup times out
- **WHEN** the CLI does not become healthy within the configured timeout
- **THEN** the adapter becomes unavailable or error while the native application remains responsive and usable locally

### Requirement: Runtime model discovery
The adapter SHALL discover models from the running provider, expose provider and model identities, persist the exact model per operation when available, and explicitly handle a saved model that is no longer offered. It SHALL NOT rely on a hard-coded model named latest (`WISP-FR-PROV-001`–`006`, `WISP-TS-COP-011`–`012`).

#### Scenario: Saved model disappears
- **WHEN** model discovery no longer returns the session's saved model
- **THEN** WISP requests a new selection or identifies the provider default before starting the operation

### Requirement: WISP-configured provider sessions
Each Copilot session SHALL use WISP system instructions, streaming, selected model, WISP tools, WISP session filesystem, permission and input handlers, and hooks. The instruction SHALL describe host control, relative paths, approval, supported structured input, non-executable UI, no hidden-reasoning display, and knowledge-worker-oriented answers without claiming unavailable capabilities (`WISP-TS-COP-013`–`015`).

#### Scenario: Create a provider session
- **WHEN** WISP begins the first Copilot operation in a session
- **THEN** the adapter creates a session configured only with WISP-declared capabilities and stores its ID as an opaque provider reference

### Requirement: Resume failure with bounded recreation
Failure to resume a provider session SHALL preserve canonical WISP history and offer or create a new provider session using a bounded, disclosed context strategy rather than silently sending the entire history (`WISP-TS-COP-014`–`015`).

#### Scenario: Recreate an expired Copilot session
- **WHEN** Copilot rejects a saved continuation reference
- **THEN** WISP records the failure, retains local history, creates a fresh continuation, and supplies only the configured bounded visible context

### Requirement: Explicit capability limitations
Controls and operations SHALL reflect declared or observed provider capabilities. Unsupported streaming, cancellation, tools, structured input, attachments, model selection, or usage reporting SHALL be identified as a limitation of the active provider rather than silently failing or redefining WISP globally (`WISP-FR-PROV-011`–`012`).

#### Scenario: Provider lacks structured elicitation
- **WHEN** the active provider declares no structured-elicitation support
- **THEN** WISP disables or explains that provider-specific function without disabling ordinary WISP sessions or mock-provider forms

