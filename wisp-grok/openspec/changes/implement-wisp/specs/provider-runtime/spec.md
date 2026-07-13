## ADDED Requirements

### Requirement: Provider-neutral contracts
WISP SHALL define provider-neutral domain contracts for providers, sessions, operations, events, capabilities, and errors. Provider-specific types SHALL NOT appear in the public application or UI contracts (`WISP-TS-PROV-001`–`003`).

#### Scenario: Swap providers
- **WHEN** the user switches from the mock provider to Copilot (or back)
- **THEN** the rest of the application continues to use only WISP domain types and events

### Requirement: Deterministic mock provider
WISP SHALL include a fully deterministic mock provider that requires no network or credentials and can simulate streaming, delays, cancellation, errors, approvals, forms, tools, and unsupported artefacts for tests and development (`WISP-FR-APP-001`, `WISP-TS-MOCK-*`).

#### Scenario: Use mock for acceptance
- **WHEN** tests or a user select the mock provider
- **THEN** a complete interaction (message, streaming response, tool use, approval) completes with predictable output and no external dependencies

### Requirement: GitHub Copilot adapter confinement
The GitHub Copilot adapter SHALL be confined to the `wisp-provider-copilot` crate. It SHALL use exactly `ClientMode::Empty` and the SDK-managed bundled CLI. No other crate SHALL depend on the Copilot SDK (`WISP-TS-COP-001`–`008`, `WISP-TS-ARCH-006`).

#### Scenario: Copilot unavailable
- **WHEN** valid Copilot credentials are absent
- **THEN** the native window, workspace browser, stored sessions, and mock provider remain fully usable

### Requirement: Model discovery and selection
WISP SHALL discover available models from the active provider at runtime and SHALL allow the user to see and, where supported, select the model used for an operation (`WISP-FR-PROVIDER-005`–`006`).

#### Scenario: Discover models
- **WHEN** the Copilot adapter starts successfully
- **THEN** the list of models reported by the provider is available for display and selection

### Requirement: Streaming and event mapping
The adapter SHALL translate provider streaming deltas into incremental WISP assistant messages. Reasoning content SHALL be suppressed and never rendered or persisted (`WISP-TS-COP-003`–`004`, `WISP-TS-COP-019`).

#### Scenario: Stream text response
- **WHEN** the provider emits message deltas
- **THEN** WISP updates a single assistant response incrementally without duplicating final content or showing reasoning

### Requirement: Provider lifecycle and error handling
The adapter SHALL perform bounded startup, health checks, model discovery, session creation, and shutdown. Failures SHALL be mapped to typed WispError values with safe summaries (`WISP-TS-COP-009`–`010`, `WISP-TS-APP-004`).

#### Scenario: Provider startup failure
- **WHEN** the real provider fails to start
- **THEN** a clear, non-technical error is shown and the rest of the application (including mock) continues to function
