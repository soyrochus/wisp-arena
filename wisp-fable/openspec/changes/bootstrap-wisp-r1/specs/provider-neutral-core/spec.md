# provider-neutral-core

Provider-neutral domain model, provider contracts, registry, capability handling, and the mandatory mock provider. Covers `WISP-TS-ARCH-001/-004..006`, `WISP-TS-PROV-*`, `WISP-FR-PROV-*`, tech spec §9/§12/§23.

## ADDED Requirements

### Requirement: Provider-neutral domain model
The domain crate SHALL define provider-neutral types: strongly typed IDs (`WorkspaceId`, `SessionId`, `OperationId`, `MessageId`, `ToolCallId`, `ApprovalId`, `InteractionId`, `ArtefactId`, `ProviderId`, `ModelId`), `ProviderIdentity`, `ProviderCapabilities`, the `OperationState` machine, the `AgentEvent` model, and typed `WispError`. Provider SDK types MUST NOT appear in the public interfaces of the domain, application, UI, workspace, persistence, or tool crates; provider session identifiers exist only as opaque `ProviderSessionRef` wrappers that are never parsed. (`WISP-TS-ARCH-001`, tech spec §9)

#### Scenario: Dependency boundary holds (WISP-TS-AC-ARCH-001)
- **WHEN** workspace dependency metadata is inspected
- **THEN** only `wisp-provider-copilot` depends on `github-copilot-sdk`, and only `wisp-ui-egui` and the desktop composition root depend on egui/eframe

### Requirement: Provider contract
Providers SHALL implement a common async contract equivalent to `AgentProvider` (identity, capabilities, start, status, list_models, create_session, resume_session, shutdown) and `AgentSession` (start_operation with event sink, cancel, disconnect). Adapters MUST emit only normalised WISP events, map errors to typed `WispError` with redacted diagnostics, and declare capabilities explicitly from observed functionality. Adding a future provider MUST NOT require changes to the workspace gateway, approval broker, artefact model, session store, or principal UI layout. (`WISP-TS-PROV-001..003`, `WISP-TS-ARCH-004..006`)

#### Scenario: Normalised events only
- **WHEN** any provider adapter reports progress, text, tool requests, or errors
- **THEN** the application core receives only provider-neutral `AgentEvent` values, never SDK types

### Requirement: Provider visibility and selection
WISP SHALL display the active provider identity, the model identity when reported, and provider state in understandable terms (unavailable, connecting/starting, ready, working, authentication required, error). With multiple configured providers the user SHALL be able to select one for a new session or operation without understanding SDK details. Unsupported capabilities SHALL be handled explicitly — a disabled control with a provider-specific explanation — never a silently non-functional control, and a provider limitation SHALL be presented as that provider's limitation. (`WISP-FR-PROV-001..006`, `WISP-FR-PROV-011`, `WISP-FR-PROV-012`)

#### Scenario: Capability gap is explicit
- **WHEN** the active provider does not support model discovery
- **THEN** the model selector is shown as unavailable for this provider with an explanation, rather than appearing functional and doing nothing

### Requirement: Mock provider
A deterministic mock provider SHALL implement the same contract as the real adapter, requiring no network or credentials, and SHALL support at least: successful streamed answer, delayed answer, cancellation, provider error, approval request, form request, tool request, unsupported artefact, malformed provider event, and late event after cancellation. UI and application acceptance tests MUST run against it. (`WISP-TS-ARCH-005`, `WISP-TS-TEST-001`, tech spec §23)

#### Scenario: Mock needs nothing external (WISP-TS-AC-ARCH-002)
- **WHEN** the mock provider is selected and the user opens a workspace and sends a message
- **THEN** a streamed response completes without any Copilot SDK client or CLI process

#### Scenario: Malformed event scenario
- **WHEN** the mock provider emits a malformed event
- **THEN** the application records a diagnostic, shows a safe user-visible outcome, and does not crash or corrupt state

### Requirement: Operation state machine invariants
An operation SHALL move through the defined states (Created, Starting, Running, WaitingForApproval, WaitingForInput, Cancelling, Completed, Cancelled, Failed) with exactly one terminal transition. Events arriving after a terminal state MUST be ignored and recorded as diagnostics, and terminating an operation MUST invalidate its pending approvals and input requests. (tech spec §9.3, `WISP-FR-OP-002`, `WISP-FR-OP-008`)

#### Scenario: Late event after termination
- **WHEN** a text delta arrives for an operation already in the Cancelled state
- **THEN** the delta is discarded from user-visible state and logged as a diagnostic
