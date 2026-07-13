# copilot-provider

GitHub Copilot adapter: SDK client lifecycle, authentication, model discovery, sessions, streaming, handlers, and containment. Covers `WISP-TS-COP-*` and the provider parts of `WISP-FR-PROV-*`.

## ADDED Requirements

### Requirement: Contained SDK client configuration
The adapter SHALL use the official `github-copilot-sdk` crate (pinned 1.0.6) with `ClientMode::Empty` — never `ClientMode::CopilotCli` in production. Every enabled capability MUST be intentional and visible in configuration or adapter code. The client SHALL use stdio transport, the SDK-managed bundled CLI extracted to the application cache (with `COPILOT_CLI_PATH` as explicit administrator override, no `PATH` scanning), an explicit working directory, and a minimised child environment built from an allowlist that removes unrelated secrets. SDK and resolved CLI versions SHALL appear in provider diagnostics. (`WISP-TS-COP-001..004`, `WISP-TS-SEC-004`)

#### Scenario: Empty mode verified (WISP-TS-AC-COP-001)
- **WHEN** the adapter starts with valid credentials
- **THEN** it uses `ClientMode::Empty`, performs a health check, discovers models, and reports Ready

#### Scenario: Environment is minimised
- **WHEN** the Copilot CLI child process is spawned
- **THEN** its environment contains only allowlisted variables, and unrelated secrets such as `OPENAI_API_KEY` or `AWS_SECRET_ACCESS_KEY` are absent

### Requirement: Authentication states
The adapter SHALL prefer stored Copilot CLI credentials (`use_logged_in_user = true`), then an enterprise-supplied token via secure storage, then an environment token for development. Missing authentication SHALL surface as an `AuthenticationRequired` status with plain-language guidance — not a tight CLI restart loop. Tokens MUST never be stored in workspace or session files, never displayed after entry, and always redacted from logs and errors. (`WISP-TS-COP-005..008`, `WISP-FR-PROV-007..010`, `WISP-SEC-CRED-001..003`)

#### Scenario: Unauthenticated start
- **WHEN** no Copilot credentials are available at provider start
- **THEN** the provider status becomes AuthenticationRequired with an ordinary-language explanation, and the CLI is not restarted in a loop

### Requirement: Startup, health, and failure isolation
Provider startup MAY be lazy, MUST have a timeout, and MUST remain cancellable during shutdown. Health is verified through the SDK ping before Ready is reported; model discovery runs after successful startup using the SDK's runtime listing (no hard-coded model list). A failed startup MUST leave the mock provider, local workspace functions, and stored sessions usable. (`WISP-TS-COP-009..012`)

#### Scenario: Startup failure isolated (WISP-TS-AC-COP-002)
- **WHEN** Copilot startup fails
- **THEN** the native window, workspace browser, stored sessions, and mock provider remain usable

#### Scenario: Previously selected model vanished
- **WHEN** the persisted model is not in the discovered model list
- **THEN** WISP requests a new selection or uses a clearly identified default

### Requirement: Session creation, resumption, and system instructions
Provider sessions SHALL be created with streaming enabled, WISP system instructions, WISP permission/elicitation/user-input handlers, WISP hooks, WISP tool declarations, WISP session-filesystem provider, and memory and infinite sessions disabled. Copilot session IDs persist only as `ProviderSessionRef`. Resume failure SHALL fall back to creating a new provider session after notifying the application, never deleting WISP history; prior WISP history MUST NOT be sent in full without a bounded context strategy. The system instruction SHALL state the host relationship, workspace-relative tool paths, approval requirements, elicitation usage, rejection of executable UI, and non-technical answer style — and MUST NOT grant unenabled capabilities. (`WISP-TS-COP-013..015`, tech spec §13.9, `WISP-TS-COP-037`, `WISP-TS-COP-038`)

#### Scenario: Resume falls back safely
- **WHEN** resuming a stored provider session fails
- **THEN** the adapter notifies the application, creates a fresh provider session, and the WISP-owned history is unchanged

### Requirement: Streaming and reasoning suppression
Streaming SHALL be enabled and mapped: assistant deltas append `TextDelta` correlated to the active operation; the final message is reconciled with accumulated deltas so content is not duplicated; provider status, errors, tool and compaction events map to normalised events or activity; unknown events become redacted diagnostics and MUST NOT alter core state. `assistant.reasoning` and `assistant.reasoning_delta` content MUST be discarded from user-visible history and never persisted or logged; at most it may drive a generic Working status. (`WISP-TS-COP-016..019`, `WISP-TS-OBS-001`)

#### Scenario: No duplicate final content (WISP-TS-AC-COP-003)
- **WHEN** the provider emits deltas followed by a final message
- **THEN** one assistant response updates incrementally and the final content appears exactly once

#### Scenario: Reasoning is dropped (WISP-TS-AC-COP-004)
- **WHEN** the provider emits reasoning deltas
- **THEN** the reasoning text is neither displayed, persisted, nor logged

### Requirement: Cancellation mapping
Cancellation SHALL set the operation to Cancelling, invalidate pending approvals and interactions, call `session.abort()`, signal tool cancellation where supported, wait up to a bounded timeout for acknowledgement, then mark the local operation Cancelled regardless, discarding late events diagnostically. Cancellation MUST NOT block the UI thread, and a cancelled operation MUST NOT accept later tool or approval results. (`WISP-TS-COP-020`, `WISP-TS-COP-021`)

#### Scenario: Cancel with unresponsive provider (WISP-TS-AC-COP-005)
- **WHEN** the user cancels and the provider does not acknowledge within the timeout
- **THEN** the local operation reaches Cancelled, pending interactions are invalidated, and late results are ignored except as diagnostics

### Requirement: Session filesystem delegation
Provider filesystem access SHALL go through the SDK `SessionFsProvider` implemented by WISP, delegating to the Workspace Gateway and path policy. The adapter MUST NOT perform direct unrestricted `std::fs` access for provider-originated paths. The implementation MUST be concurrency-safe, writes received through delegation MUST pass the same write policy as explicit tools, and concurrent writes to one resource SHALL be serialised by a path-keyed async lock. (`WISP-TS-COP-022..024`)

#### Scenario: Delegated write needs approval
- **WHEN** the CLI requests a file write through session-filesystem delegation
- **THEN** the request passes the same approval policy as an explicit write tool and no mutation happens before approval

### Requirement: Handler bridging
The SDK `PermissionHandler` SHALL bridge to the central Approval Broker asynchronously (never blocking an OS or UI thread), carrying a stable WISP approval ID and the original provider request ID, returning rejection/cancellation if the operation is cancelled; session-scoped approval caches are owned by WISP. The `ElicitationHandler` SHALL map supported form elicitations (object root; string, boolean, integer, number, single-choice fields) to form interactions with validation before rendering and again before returning values; unsupported schemas or modes produce a safe explanation and an unsupported/cancelled result; URLs never open automatically. The `UserInputHandler` SHALL map to question interactions tied to the originating session and operation; questions from inactive operations are rejected. (`WISP-TS-COP-028..035`)

#### Scenario: Unsupported elicitation (WISP-TS-AC-INT-002)
- **WHEN** Copilot requests an elicitation with a nested-array schema
- **THEN** WISP shows a safe explanation and returns an unsupported or cancelled status without crashing

### Requirement: Hooks, errors, and prohibited features
Session hooks SHALL produce normalised activity records (session lifecycle, prompt submitted, tool requested/approved/denied/completed, provider error, disconnect) but MUST NOT be the sole policy enforcement point. Provider errors map to typed WISP errors; raw SDK error display is prohibited where it may contain tokens, paths, or payloads. Copilot memory, infinite sessions, Canvas, and remote telemetry export remain disabled in R1; `ApproveAllHandler` is prohibited outside tests. (`WISP-TS-COP-025`, `WISP-TS-COP-036..039`, tech spec §13.21)

#### Scenario: Error redaction
- **WHEN** the SDK returns an error containing a token or absolute local path
- **THEN** the user-visible message contains a safe summary and next step, with sensitive detail only in redacted local diagnostics
