# WISP Technical Specification — GitHub Copilot Implementation

**Document status:** Draft implementation specification  
**Version:** 0.1.0  
**Date:** 2026-07-12  
**Product:** WISP  
**Implementation profile:** GitHub Copilot  
**Client stack:** Rust + egui/eframe  
**Companion document:** `functional-definition.md`

---

## 1. Purpose

This document defines the technical architecture and implementation requirements for the first WISP implementation using the GitHub Copilot SDK for Rust and a native desktop client built with `egui` through `eframe`.

It translates the product behaviour defined in `functional-definition.md` into an implementable Rust architecture. It defines:

- the system decomposition;
- dependency direction;
- provider-neutral application contracts;
- the GitHub Copilot adapter;
- the native desktop UI model;
- workspace and tool security;
- interaction and approval handling;
- persistence;
- concurrency;
- packaging;
- test requirements; and
- implementation acceptance criteria.

This is an implementation specification, not a generic GitHub Copilot SDK tutorial. GitHub Copilot is the first provider integration, but provider-specific SDK types and behaviour MUST remain confined to the provider adapter.

The functional definition remains authoritative for user-visible behaviour. This document is authoritative for the technical structure of the GitHub Copilot implementation.

---

## 2. Scope

### 2.1 Included

This specification covers an initial native WISP desktop application with:

- a Rust application core;
- an `egui`/`eframe` desktop UI;
- a GitHub Copilot provider adapter using the official Rust SDK;
- a mock provider adapter for local development and tests;
- local workspace browsing and text/image preview;
- persistent WISP sessions;
- streamed assistant output;
- provider model discovery and selection;
- WISP-controlled read and write tools;
- structured user-input requests;
- explicit approval requests;
- an activity journal;
- safe structured artefacts;
- clean cancellation and shutdown; and
- cross-platform packaging for Windows, Linux, and macOS where supported by the selected dependencies.

### 2.2 Excluded

The following are outside this implementation:

- an IDE or source editor;
- a terminal emulator;
- unrestricted shell access;
- browser automation;
- multi-user or server operation;
- remote workspaces;
- arbitrary runtime plug-ins;
- provider-generated executable UI;
- a web client or browser-based shell;
- Tauri, Electron, React, Node.js, or a local HTTP API;
- multiple simultaneous active providers in one operation;
- hidden chain-of-thought display or persistence;
- GitHub repository hosting integration beyond ordinary local files; and
- implementation of providers other than GitHub Copilot and the mock provider.

The architecture MUST permit later provider adapters without requiring changes to the domain, workspace, approval, persistence, or UI contracts.

---

## 3. Normative language

The terms **MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT**, and **MAY** are normative.

Technical requirements use these prefixes:

- `WISP-TS-ARCH-*` — architecture and dependency rules;
- `WISP-TS-UI-*` — desktop UI rules;
- `WISP-TS-PROV-*` — provider-neutral contracts;
- `WISP-TS-COP-*` — GitHub Copilot adapter requirements;
- `WISP-TS-WS-*` — workspace and resource access;
- `WISP-TS-TOOL-*` — tool execution;
- `WISP-TS-APP-*` — approvals and user interaction;
- `WISP-TS-PERS-*` — persistence;
- `WISP-TS-SEC-*` — security controls;
- `WISP-TS-OBS-*` — logging and observability;
- `WISP-TS-TEST-*` — test and validation requirements;
- `WISP-TS-PKG-*` — packaging and deployment.

---

## 4. Validated technical baseline

The first implementation MUST use a frozen dependency baseline rather than resolving “latest” packages during each build.

The baseline validated for this document is:

| Component | Baseline |
|---|---:|
| Rust toolchain | 1.94.0 or later |
| GitHub Copilot SDK for Rust | 1.0.6 |
| `eframe` | 0.35.0 |
| `egui` | 0.35.0 |
| Async runtime | Tokio 1.x |
| Rust edition | 2024 |

The GitHub Copilot Rust SDK exposes a `Client` and per-session `Session`, while communication with the managed Copilot CLI uses JSON-RPC over standard I/O or TCP. The SDK can manage CLI process startup, health checks, and shutdown.[^copilot-sdk] The SDK requires Rust 1.94.0 or later in the validated release.[^copilot-rust]

`egui` is an immediate-mode GUI library, and `eframe` is the standard application framework for native or web applications built entirely with `egui`.[^egui][^eframe] WISP uses only the native desktop path.

### 4.1 Version policy

`Cargo.lock` MUST be committed.

The initial implementation SHOULD pin the principal dependencies exactly:

```toml
[workspace.package]
edition = "2024"
rust-version = "1.94"

[workspace.dependencies]
eframe = "=0.35.0"
egui = "=0.35.0"
github-copilot-sdk = { version = "=1.0.6", features = ["derive", "bundled-cli"] }
```

A later update to Rust, `egui`, `eframe`, or the Copilot SDK MUST be performed through an explicit change that includes:

- release-note review;
- protocol and API compatibility review;
- full test execution;
- packaging validation; and
- update of this baseline or an implementation-specific dependency record.

`egui` evolves rapidly and can introduce breaking changes between releases. WISP MUST therefore avoid unbounded version ranges for the UI baseline.

---

## 5. Architectural principles

### 5.1 WISP owns the application

WISP owns:

- the workspace boundary;
- resource enumeration and preview;
- canonical session history;
- normalised provider events;
- tool definitions;
- tool execution;
- approval policy;
- interactive artefacts;
- the activity journal;
- user preferences; and
- application shutdown.

The GitHub Copilot adapter owns only:

- Copilot client lifecycle;
- Copilot session lifecycle;
- translation between WISP contracts and SDK contracts;
- provider authentication configuration;
- provider model discovery;
- provider event translation; and
- provider-specific diagnostics.

`WISP-TS-ARCH-001` — GitHub Copilot SDK types MUST NOT appear in the public interfaces of the domain, application, UI, workspace, persistence, or tool crates.

### 5.2 Native desktop architecture

WISP MUST be a native Rust desktop application.

`WISP-TS-ARCH-002` — The application MUST NOT require a browser runtime, a local web server, Node.js, or JavaScript.

`WISP-TS-ARCH-003` — The `egui` update/render cycle MUST remain free of blocking filesystem, provider, persistence, and tool operations.

### 5.3 Provider neutrality

`WISP-TS-ARCH-004` — The application core MUST depend on provider-neutral traits and data types.

`WISP-TS-ARCH-005` — A mock provider MUST implement the same provider contract as the Copilot adapter.

`WISP-TS-ARCH-006` — Adding a future provider MUST NOT require changes to the workspace gateway, approval broker, artefact model, session store, or principal UI layout.

### 5.4 Host-controlled agency

`WISP-TS-ARCH-007` — A provider MUST NOT receive unrestricted local filesystem or process access.

`WISP-TS-ARCH-008` — Every provider-requested local action MUST pass through the WISP Tool Broker.

`WISP-TS-ARCH-009` — The UI MUST present approval decisions, but the UI MUST NOT execute the approved operation directly.

### 5.5 Canonical WISP state

`WISP-TS-ARCH-010` — WISP-owned session history is canonical.

Copilot session state is an optional continuation mechanism. A missing or invalid Copilot session reference MUST NOT make a WISP session unreadable.

---

## 6. System context

```text
┌───────────────────────────────────────────────────────────────────────┐
│ WISP Desktop                                                         │
│                                                                       │
│  egui / eframe UI                                                     │
│      │ user intents                              ▲ view state/events   │
│      ▼                                           │                     │
│  Application Coordinator ──────────────────────────────────────────── │
│      │                                                                │
│      ├── Workspace Service                                            │
│      ├── Session Service                                              │
│      ├── Provider Registry                                            │
│      ├── Tool Broker                                                  │
│      ├── Approval Broker                                              │
│      ├── Interaction Broker                                           │
│      ├── Artefact Registry                                            │
│      ├── Activity Journal                                             │
│      └── Settings / Credential Service                                │
│              │                                                        │
│              ▼                                                        │
│      GitHub Copilot Adapter                                           │
│              │ github-copilot-sdk                                     │
└──────────────┼────────────────────────────────────────────────────────┘
               │ JSON-RPC over stdio by default
               ▼
       Managed GitHub Copilot CLI
               │
               ▼
       GitHub-hosted Copilot service
```

No HTTP boundary is required inside WISP.

The desktop process may spawn the managed Copilot CLI supplied by the SDK, but the CLI remains a provider implementation detail.

---

## 7. Recommended Rust workspace structure

The implementation SHOULD use a Cargo workspace with dependency-enforced boundaries:

```text
wisp/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── functional-definition.md
├── technical-specification-github-copilot.md
│
├── apps/
│   └── wisp-desktop/
│       ├── Cargo.toml
│       └── src/
│           └── main.rs
│
├── crates/
│   ├── wisp-domain/
│   │   └── src/
│   │       ├── ids.rs
│   │       ├── provider.rs
│   │       ├── session.rs
│   │       ├── operation.rs
│   │       ├── interaction.rs
│   │       ├── artefact.rs
│   │       ├── tool.rs
│   │       ├── activity.rs
│   │       └── error.rs
│   │
│   ├── wisp-application/
│   │   └── src/
│   │       ├── coordinator.rs
│   │       ├── commands.rs
│   │       ├── events.rs
│   │       ├── provider_registry.rs
│   │       ├── session_service.rs
│   │       ├── tool_broker.rs
│   │       ├── approval_broker.rs
│   │       └── interaction_broker.rs
│   │
│   ├── wisp-workspace/
│   │   └── src/
│   │       ├── gateway.rs
│   │       ├── tree.rs
│   │       ├── preview.rs
│   │       ├── path_policy.rs
│   │       └── watcher.rs
│   │
│   ├── wisp-persistence/
│   │   └── src/
│   │       ├── app_store.rs
│   │       ├── session_store.rs
│   │       ├── migrations.rs
│   │       └── atomic_write.rs
│   │
│   ├── wisp-provider-copilot/
│   │   └── src/
│   │       ├── adapter.rs
│   │       ├── client_runtime.rs
│   │       ├── session_runtime.rs
│   │       ├── event_mapper.rs
│   │       ├── fs_provider.rs
│   │       ├── permission_handler.rs
│   │       ├── elicitation_handler.rs
│   │       ├── user_input_handler.rs
│   │       ├── hooks.rs
│   │       └── error_mapper.rs
│   │
│   ├── wisp-provider-mock/
│   │   └── src/
│   │       └── lib.rs
│   │
│   └── wisp-ui-egui/
│       └── src/
│           ├── app.rs
│           ├── state.rs
│           ├── top_bar.rs
│           ├── resources.rs
│           ├── interaction.rs
│           ├── composer.rs
│           ├── activity.rs
│           ├── sessions.rs
│           ├── approvals.rs
│           ├── forms.rs
│           ├── markdown.rs
│           └── theme.rs
│
└── tests/
    ├── fixtures/
    ├── conformance/
    └── integration/
```

This split is recommended because it prevents accidental coupling between `egui`, the Copilot SDK, persistence, and the domain.

A single-crate prototype MAY be used for a preliminary spike, but the first deliverable accepted as WISP R1 SHOULD use the workspace structure above or demonstrate equivalent compile-time dependency boundaries.

---

## 8. Dependency direction

Permitted dependencies:

```text
wisp-desktop
 ├── wisp-ui-egui
 ├── wisp-application
 ├── wisp-workspace
 ├── wisp-persistence
 ├── wisp-provider-copilot
 └── wisp-provider-mock

wisp-ui-egui ───────────► wisp-application, wisp-domain
wisp-application ───────► wisp-domain
wisp-workspace ─────────► wisp-domain
wisp-persistence ───────► wisp-domain
wisp-provider-copilot ──► wisp-domain
wisp-provider-mock ─────► wisp-domain
wisp-domain ────────────► no WISP crate
```

Prohibited dependencies:

- `wisp-domain` → `egui`;
- `wisp-domain` → `github-copilot-sdk`;
- `wisp-application` → `github-copilot-sdk`;
- `wisp-ui-egui` → `github-copilot-sdk`;
- `wisp-provider-copilot` → `wisp-ui-egui`;
- `wisp-workspace` → provider crates;
- persistence → UI;
- provider callbacks → direct filesystem or process execution.

`WISP-TS-ARCH-011` — The workspace MUST compile with dependency checks that preserve these directions.

---

## 9. Domain model

The domain crate MUST define provider-neutral types.

### 9.1 Identity types

Identifiers SHOULD be strongly typed newtypes:

```rust
pub struct WorkspaceId(pub Uuid);
pub struct SessionId(pub Uuid);
pub struct OperationId(pub Uuid);
pub struct MessageId(pub Uuid);
pub struct ToolCallId(pub Uuid);
pub struct ApprovalId(pub Uuid);
pub struct InteractionId(pub Uuid);
pub struct ArtefactId(pub Uuid);
pub struct ProviderId(pub String);
pub struct ModelId(pub String);
```

Provider-specific identifiers MUST use explicit wrappers:

```rust
pub struct ProviderSessionRef {
    pub provider: ProviderId,
    pub opaque_id: String,
}
```

The opaque provider ID MUST NOT be parsed or used as a WISP session ID.

### 9.2 Provider identity and capabilities

```rust
pub struct ProviderIdentity {
    pub id: ProviderId,
    pub display_name: String,
    pub implementation_version: Option<String>,
}

pub struct ProviderCapabilities {
    pub streaming: bool,
    pub cancellation: bool,
    pub model_discovery: bool,
    pub session_resume: bool,
    pub tool_calls: bool,
    pub structured_elicitation: bool,
    pub freeform_user_input: bool,
    pub usage_reporting: bool,
    pub image_attachments: bool,
}
```

Capabilities MUST represent observed adapter functionality, not marketing claims.

### 9.3 Operation lifecycle

```rust
pub enum OperationState {
    Created,
    Starting,
    Running,
    WaitingForApproval(ApprovalId),
    WaitingForInput(InteractionId),
    Cancelling,
    Completed,
    Cancelled,
    Failed,
}
```

Rules:

- an operation begins in `Created`;
- `Completed`, `Cancelled`, and `Failed` are terminal;
- one terminal transition is allowed;
- events received after a terminal transition MUST be ignored and recorded as diagnostics;
- pending approvals and input requests MUST be invalidated when the operation terminates.

### 9.4 Provider-neutral event model

```rust
pub enum AgentEvent {
    TextDelta {
        operation_id: OperationId,
        text: String,
    },
    MessageCompleted {
        operation_id: OperationId,
        content: String,
    },
    StatusChanged {
        operation_id: OperationId,
        status: AgentStatus,
    },
    ArtefactProduced {
        operation_id: OperationId,
        artefact: UiArtefact,
    },
    ArtefactUpdated {
        operation_id: OperationId,
        artefact: UiArtefact,
    },
    ToolRequested {
        operation_id: OperationId,
        request: ToolRequest,
    },
    ApprovalRequired {
        operation_id: OperationId,
        request: ApprovalRequest,
    },
    InteractionRequired {
        operation_id: OperationId,
        request: InteractionRequest,
    },
    UsageReported {
        operation_id: OperationId,
        usage: UsageReport,
    },
    ActivityReported {
        operation_id: OperationId,
        entry: ActivityEntry,
    },
    Completed {
        operation_id: OperationId,
    },
    Cancelled {
        operation_id: OperationId,
    },
    Failed {
        operation_id: OperationId,
        error: WispError,
    },
}
```

The exact Rust representation MAY differ, but all listed semantics MUST be representable.

---

## 10. Application command and event boundary

The UI sends commands to the application coordinator. It does not invoke services directly.

Indicative commands:

```rust
pub enum AppCommand {
    OpenWorkspace,
    CloseWorkspace,
    RefreshWorkspace,
    SelectResource(ResourcePath),
    RemoveContextResource(ResourcePath),
    CreateSession,
    SelectSession(SessionId),
    RenameSession(SessionId, String),
    DeleteSession(SessionId),
    SelectProvider(ProviderId),
    SelectModel(ModelId),
    SendMessage {
        session_id: SessionId,
        text: String,
        resources: Vec<ResourceReference>,
    },
    CancelOperation(OperationId),
    ResolveApproval {
        approval_id: ApprovalId,
        decision: ApprovalDecision,
    },
    SubmitInteraction {
        interaction_id: InteractionId,
        values: serde_json::Value,
    },
    CancelInteraction(InteractionId),
    ToggleResourcesPanel,
    ToggleActivityPanel,
    ShutdownRequested,
}
```

Application events include:

- workspace state changes;
- tree-loading results;
- preview results;
- provider status changes;
- session changes;
- agent events;
- activity entries;
- persistence errors;
- shutdown readiness.

`WISP-TS-ARCH-012` — The UI MUST render from application state and event updates. It MUST NOT treat provider callbacks as UI callbacks.

---

## 11. Concurrency and runtime model

### 11.1 Threads and runtimes

The application uses:

1. the native `eframe` UI thread;
2. a Tokio runtime for provider, tool, workspace, and persistence tasks;
3. provider-managed child-process I/O for the Copilot CLI.

The Tokio runtime MAY be:

- a dedicated multi-thread runtime owned by the composition root; or
- a dedicated runtime thread exposing handles to application services.

It MUST NOT be started and stopped inside `eframe::App::update`.

### 11.2 Channels

The recommended communication model is:

```text
egui thread
   │ AppCommand
   ▼
bounded command channel
   │
application runtime
   │ AppEvent
   ▼
bounded event channel
   │
egui state reducer
```

Use Tokio channels on the async side. A cross-thread receiver suitable for non-async polling MAY be used on the UI side.

`WISP-TS-ARCH-013` — High-volume text deltas MUST be coalesced or bounded so that a slow UI cannot create unbounded memory growth.

`WISP-TS-ARCH-014` — After processing incoming events, the runtime MUST request an `egui` repaint through a safe repaint handle.

### 11.3 Locking

- global locks MUST NOT be held across `.await`;
- session state SHOULD be partitioned by session or operation;
- path-specific writes SHOULD be serialised;
- persistence writes SHOULD use a single writer or per-session serialisation;
- provider event loops MUST not call UI code while holding SDK or application locks.

---

## 12. Provider-neutral interface

The domain/application boundary SHOULD expose contracts equivalent to:

```rust
#[async_trait::async_trait]
pub trait AgentProvider: Send + Sync {
    fn identity(&self) -> ProviderIdentity;
    fn capabilities(&self) -> ProviderCapabilities;

    async fn start(&self) -> Result<(), WispError>;
    async fn status(&self) -> ProviderStatus;
    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, WispError>;

    async fn create_session(
        &self,
        request: CreateProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError>;

    async fn resume_session(
        &self,
        request: ResumeProviderSession,
    ) -> Result<Box<dyn AgentSession>, WispError>;

    async fn shutdown(&self) -> Result<(), WispError>;
}

#[async_trait::async_trait]
pub trait AgentSession: Send + Sync {
    fn provider_session_ref(&self) -> ProviderSessionRef;

    async fn start_operation(
        &self,
        request: AgentRequest,
        sink: AgentEventSink,
    ) -> Result<OperationHandle, WispError>;

    async fn cancel(&self, operation_id: OperationId) -> Result<(), WispError>;
    async fn disconnect(&self) -> Result<(), WispError>;
}
```

This signature is indicative. The implementation MAY use associated types or message-passing handles, provided the abstraction remains object-safe where dynamic provider selection requires it.

`WISP-TS-PROV-001` — Provider adapters MUST emit only normalised WISP events to the application core.

`WISP-TS-PROV-002` — Provider errors MUST be mapped to typed WISP errors while retaining redacted provider diagnostics.

`WISP-TS-PROV-003` — Provider capabilities MUST be queried or declared explicitly.

---

## 13. GitHub Copilot adapter

### 13.1 SDK role

The adapter uses the official `github-copilot-sdk` crate.

The SDK process model is:

```text
WispCopilotAdapter
    ↓
github_copilot_sdk::Client
    ↓
github_copilot_sdk::Session
    ↓ JSON-RPC
managed Copilot CLI server
```

The SDK is the only WISP crate permitted to depend on `github-copilot-sdk`.

### 13.2 Client mode

The adapter MUST configure:

```rust
ClientMode::Empty
```

The SDK documents `ClientMode::CopilotCli` as CLI-like ambient behaviour with tools and capabilities that can access the host environment, while `ClientMode::Empty` disables optional features until the application explicitly opts in.[^client-mode]

`WISP-TS-COP-001` — WISP MUST NOT use the default `ClientMode::CopilotCli` for production operation.

`WISP-TS-COP-002` — Every Copilot capability enabled by WISP MUST be intentional and represented in configuration or adapter code.

### 13.3 Client options

The initial adapter SHOULD construct `ClientOptions` with:

- `mode = ClientMode::Empty`;
- standard-I/O transport;
- the SDK-managed bundled CLI;
- an explicit WISP-controlled working directory;
- a reduced environment;
- provider-appropriate logging;
- session filesystem delegation;
- the selected authentication mode;
- remote sessions disabled unless later specified.

Indicative composition:

```rust
let options = ClientOptions::default()
    .with_mode(ClientMode::Empty)
    .with_cwd(runtime_directory)
    .with_env_remove("OPENAI_API_KEY")
    .with_env_remove("ANTHROPIC_API_KEY")
    .with_env_remove("AWS_SECRET_ACCESS_KEY")
    .with_session_fs(session_fs_config)
    .with_use_logged_in_user(true);
```

The exact environment-removal list is configuration-driven and MUST include secrets unrelated to GitHub Copilot.

`WISP-TS-COP-003` — The child process MUST NOT inherit the full parent process environment without review.

### 13.4 CLI packaging

The SDK’s validated release supports a build-time bundled CLI feature and platform-specific verified extraction.[^copilot-bundle]

R1 SHOULD use the default `bundled-cli` feature because it minimises end-user installation steps.

The application MUST:

- expose the SDK and CLI version in diagnostics;
- keep extraction in an application cache directory;
- handle extraction failure clearly;
- not depend on a random `copilot` executable found in `PATH`;
- allow an explicit administrator override through `COPILOT_CLI_PATH` or an application setting for diagnostic deployments.

The SDK’s `CliProgram::Resolve` does not perform ordinary `PATH` scanning in the validated release; it resolves an explicit path, `COPILOT_CLI_PATH`, or the bundled CLI.[^copilot-options]

`WISP-TS-COP-004` — The exact Copilot SDK version and resolved CLI version MUST be recorded in provider diagnostics.

### 13.5 Authentication

R1 supports these authentication paths, in order of preference:

1. stored credentials from a user already signed in through the Copilot CLI;
2. an explicit GitHub token supplied through a secure enterprise-managed mechanism;
3. environment-variable token for development and automation.

The official SDK supports stored Copilot CLI credentials, GitHub tokens, and explicit SDK credentials with a defined priority order.[^copilot-auth]

`WISP-TS-COP-005` — Tokens MUST NOT be stored in workspace files or session files.

`WISP-TS-COP-006` — A token supplied through the application MUST be held only as long as necessary and MUST be redacted from all logs and errors.

`WISP-TS-COP-007` — R1 SHOULD set `use_logged_in_user = true` for the ordinary desktop flow.

`WISP-TS-COP-008` — If authentication is unavailable, the adapter MUST report `AuthenticationRequired`; it MUST NOT repeatedly restart the CLI in a tight loop.

An embedded sign-in flow MAY be added later. R1 may rely on an existing enterprise-approved Copilot CLI sign-in, provided the UI explains the required action in ordinary terms.

### 13.6 Startup and health

At application startup:

1. WISP loads settings and session metadata.
2. The Copilot adapter is created but MAY start lazily.
3. On first provider use, or explicit provider-status request, the client starts.
4. `Client::ping` or an equivalent SDK health operation verifies readiness.
5. Model discovery runs after successful startup.
6. Provider state is emitted to the application.

Provider states:

```rust
pub enum ProviderStatus {
    NotStarted,
    Starting,
    AuthenticationRequired,
    Ready,
    Busy,
    Unavailable,
    Error { summary: String },
    Stopping,
}
```

`WISP-TS-COP-009` — Startup MUST have a timeout and MUST remain cancellable during application shutdown.

`WISP-TS-COP-010` — A failed startup MUST leave the mock provider and local workspace functions usable.

### 13.7 Model discovery and selection

The adapter MUST use the SDK’s runtime model listing rather than maintaining a hard-coded list. The SDK exposes typed model-listing RPCs and session model selection.[^copilot-models]

The application stores:

- provider ID;
- provider display name;
- model ID;
- model display label, when available;
- optional model capabilities returned by the SDK.

`WISP-TS-COP-011` — The exact model identifier used for every operation MUST be persisted when available.

`WISP-TS-COP-012` — If a previously selected model is no longer available, WISP MUST request a new selection or use a clearly identified default.

No requirement in this document is tied to a model named “latest”.

### 13.8 Session creation and resumption

When WISP creates a provider session, the adapter builds a `SessionConfig` with:

- selected model;
- streaming enabled;
- WISP system instructions;
- WISP permission handler;
- WISP elicitation handler;
- WISP user-input handler;
- WISP session hooks;
- WISP tool declarations;
- WISP session filesystem provider;
- memory disabled unless explicitly enabled by a later specification;
- infinite sessions disabled by default for R1.

The SDK supports create and resume operations, and a session has an internal event loop with handler dispatch and event subscription.[^copilot-sdk]

`WISP-TS-COP-013` — A Copilot session ID MUST be persisted only as `ProviderSessionRef`.

`WISP-TS-COP-014` — Failure to resume MUST fall back to creating a new Copilot session after notifying the application; it MUST NOT delete WISP history.

`WISP-TS-COP-015` — WISP session history MAY be summarised into provider context when a new provider session is created, but it MUST not be sent automatically in full without a bounded context strategy.

### 13.9 System instructions

The WISP system instruction supplied to Copilot MUST state:

- WISP is the host application;
- user resources are exposed only through WISP tools and session filesystem;
- tool arguments must use workspace-relative paths;
- consequential actions may require approval;
- structured user input should use supported elicitation mechanisms;
- provider-generated executable UI is not accepted;
- hidden reasoning must not be requested for display;
- the final answer should be suitable for a non-technical knowledge worker unless the user asks otherwise.

The system instruction MUST NOT grant capabilities that the application has not enabled.

A system-message transform MAY be used where needed, but WISP MUST keep the canonical instruction text in its own configuration and tests.

### 13.10 Streaming

Streaming MUST be enabled.

The SDK provides `session.subscribe()` and emits incremental assistant message deltas when streaming is enabled.[^copilot-streaming]

The adapter maps:

| Copilot event | WISP handling |
|---|---|
| assistant message delta | append `TextDelta` |
| final assistant message | reconcile and emit `MessageCompleted` |
| provider status/lifecycle | normalised `StatusChanged` or activity |
| provider error | typed `Failed` plus diagnostic activity |
| tool event | activity or tool state, correlated by tool call |
| compaction event | provider activity only |
| unknown event | redacted diagnostic activity |

`WISP-TS-COP-016` — Delta text MUST be correlated with the active WISP operation.

`WISP-TS-COP-017` — The final message MUST be reconciled with accumulated deltas to prevent duplicate content.

`WISP-TS-COP-018` — Unknown events MUST NOT alter core state without an explicit mapper.

### 13.11 Reasoning events

The SDK can emit reasoning events in addition to assistant message events when streaming is enabled.[^copilot-streaming]

WISP MUST NOT display or persist provider reasoning text as normal output.

`WISP-TS-COP-019` — `assistant.reasoning` and `assistant.reasoning_delta` content MUST be discarded from user-visible history.

The adapter MAY convert the presence of such an event into a generic status such as `Working`, but it MUST NOT preserve the reasoning text in the activity journal.

### 13.12 Cancellation

WISP cancellation maps to `Session::abort()` for the active Copilot turn.

Cancellation sequence:

1. application sets the operation to `Cancelling`;
2. pending approvals and interactions are invalidated;
3. adapter calls `session.abort()`;
4. tool cancellation is signalled where supported;
5. adapter waits for acknowledgement up to a bounded timeout;
6. local operation state becomes `Cancelled` even if the provider does not acknowledge in time;
7. late events are discarded and recorded diagnostically.

`WISP-TS-COP-020` — Cancellation MUST NOT block the UI thread.

`WISP-TS-COP-021` — A cancelled operation MUST not accept later tool or approval results.

### 13.13 SDK session filesystem

The Copilot SDK supports a host-supplied `SessionFsProvider`. When enabled, the CLI delegates per-session operations such as reading, writing, and stat calls to the host application; inbound calls can arrive concurrently.[^session-fs]

WISP MUST use this mechanism for provider filesystem access.

The Copilot adapter’s provider implementation delegates to `wisp-workspace`:

```text
Copilot sessionFs request
      ↓
WispSessionFsProvider
      ↓
WorkspaceGateway
      ↓
PathPolicy
      ↓
Tool/approval policy where applicable
      ↓
Filesystem
```

`WISP-TS-COP-022` — The Copilot adapter MUST NOT implement direct unrestricted `std::fs` access for provider-originated paths.

`WISP-TS-COP-023` — The `SessionFsProvider` implementation MUST be concurrency-safe.

`WISP-TS-COP-024` — Write operations received through session filesystem delegation MUST pass through the same write policy as explicit WISP tools.

A path-keyed async lock SHOULD serialise concurrent writes to the same resource.

### 13.14 Tool registration

The Rust SDK supports typed client-side tools with `ToolHandler` and JSON Schema generation through the `derive` feature.[^copilot-tools]

WISP MUST register only WISP-defined tools.

Initial tools:

- `wisp_list_resources`;
- `wisp_read_resource`;
- `wisp_search_resources`;
- `wisp_propose_write`;
- `wisp_apply_approved_write`.

The preferred pattern separates proposal from mutation:

1. the provider reads and analyses resources;
2. it proposes a write with target and content;
3. WISP creates a file-change artefact;
4. the user approves or rejects;
5. WISP applies the exact approved proposal;
6. the provider receives a structured result.

Direct mutation tools SHOULD NOT be advertised to the model unless they are internally guaranteed to invoke the Approval Broker before any write.

`WISP-TS-COP-025` — `ApproveAllHandler` MUST NOT be used outside tests.

`WISP-TS-COP-026` — Tool parameter schemas MUST be generated from or validated against typed Rust structures.

`WISP-TS-COP-027` — The provider MUST receive structured tool errors rather than raw panics or arbitrary host error strings.

### 13.15 Permission handler

The SDK’s `PermissionHandler` receives permission requests and returns approval or rejection decisions.[^copilot-handlers]

The WISP implementation MUST bridge permission requests to the central Approval Broker:

```text
Copilot PermissionHandler::handle
       ↓
create WISP ApprovalRequest
       ↓
emit ApprovalRequired to active operation
       ↓
render approval in central interaction surface
       ↓
user chooses allow once / allow session / reject
       ↓
ApprovalBroker validates request still current
       ↓
oneshot response to handler
       ↓
PermissionResult
```

`WISP-TS-COP-028` — The permission handler MUST wait asynchronously; it MUST NOT block an OS thread or the UI thread.

`WISP-TS-COP-029` — Approval requests MUST include a stable WISP approval ID and the original provider request ID.

`WISP-TS-COP-030` — If the operation is cancelled, the handler MUST return rejection or cancellation.

`WISP-TS-COP-031` — Session-scoped approval caches MUST be owned by WISP, not by the provider adapter.

### 13.16 Elicitation handler

The SDK’s `ElicitationHandler` can receive a message, an optional JSON Schema, and a mode such as form or URL.[^copilot-elicit]

The adapter maps supported form elicitations to `InteractionRequest::Form`.

Validation rules:

- schema root MUST be an object for R1;
- supported field types are string, boolean, integer, number, and single-choice enumeration;
- nested objects and arrays MAY be rejected in R1 with a safe explanation;
- unsupported modes produce an explicit unsupported-interaction result;
- URLs MUST not open automatically.

The handler waits on a correlated asynchronous response from the Interaction Broker.

`WISP-TS-COP-032` — Elicitation data MUST be validated before rendering.

`WISP-TS-COP-033` — User-submitted form data MUST be validated again before being returned to Copilot.

### 13.17 User input handler

The SDK’s `UserInputHandler` supports free-form questions and optional choices.[^copilot-elicit]

The adapter maps this to:

```rust
InteractionRequest::Question {
    id,
    operation_id,
    prompt,
    choices,
    allow_freeform,
}
```

The response is recorded in user-readable WISP history and returned to the handler.

`WISP-TS-COP-034` — Provider input callbacks MUST remain associated with the originating session and operation.

`WISP-TS-COP-035` — A question from an inactive or terminated operation MUST be rejected.

### 13.18 Session hooks and activity

The SDK exposes hooks for pre/post tool use, prompt submission, session lifecycle, and errors.[^copilot-hooks]

The adapter uses hooks to produce normalised activity records and to enforce defensive policy before provider-managed tool use.

At minimum, WISP records:

- session created or resumed;
- user prompt submitted;
- tool requested;
- tool approved or denied;
- tool completed or failed;
- provider error;
- session disconnected.

Raw hook payloads MAY be retained in redacted diagnostic detail, but the primary activity entry MUST be provider-neutral.

`WISP-TS-COP-036` — Hooks MUST NOT be the sole enforcement point for workspace policy; Tool Broker and Workspace Gateway validation remain mandatory.

### 13.19 Memory and infinite sessions

The SDK supports memory and persistent “infinite sessions”.[^copilot-infinite]

R1 defaults:

- Copilot memory: disabled;
- infinite sessions: disabled;
- WISP session history: enabled and canonical;
- provider session resume: enabled through the opaque provider reference.

These features are disabled because they introduce provider-controlled persistence and context behaviour that is not yet covered by WISP’s retention and transparency model.

`WISP-TS-COP-037` — Enabling Copilot memory or infinite sessions requires a separate specification covering storage, retention, user visibility, and deletion.

### 13.20 Canvas

The SDK exposes an experimental Canvas protocol, and its documentation states that the protocol may change or be removed.[^copilot-canvas]

WISP MUST NOT use Copilot Canvas as the foundation of its artefact protocol.

`WISP-TS-COP-038` — R1 MUST keep Canvas disabled.

A later adapter MAY translate a stable subset of Canvas declarations into WISP artefacts, provided no provider-specific type crosses the adapter boundary.

### 13.21 Telemetry

The SDK can forward OpenTelemetry data from the CLI.[^copilot-telemetry]

R1 requirements:

- local structured logging is mandatory;
- remote telemetry export is disabled by default;
- enabling export requires explicit administrator configuration;
- telemetry MUST NOT contain credentials, full file contents, or hidden reasoning;
- session and operation correlation IDs SHOULD be attached.

---

## 14. Workspace architecture

### 14.1 Workspace gateway

All resource operations use a `WorkspaceGateway`:

```rust
#[async_trait::async_trait]
pub trait WorkspaceGateway: Send + Sync {
    async fn list(
        &self,
        workspace: WorkspaceId,
        directory: &ResourcePath,
    ) -> Result<Vec<ResourceEntry>, WorkspaceError>;

    async fn read(
        &self,
        workspace: WorkspaceId,
        path: &ResourcePath,
        limit: ReadLimit,
    ) -> Result<ResourceContent, WorkspaceError>;

    async fn preview(
        &self,
        workspace: WorkspaceId,
        path: &ResourcePath,
    ) -> Result<ResourcePreview, WorkspaceError>;

    async fn write_atomic(
        &self,
        workspace: WorkspaceId,
        approved: ApprovedWrite,
    ) -> Result<WriteResult, WorkspaceError>;
}
```

### 14.2 Path rules

`ResourcePath` MUST represent a normalised workspace-relative path.

Every operation MUST:

1. reject absolute input;
2. reject empty or invalid platform prefixes;
3. normalise separators;
4. reject traversal components;
5. resolve against the canonical workspace root;
6. detect symlink or junction escape;
7. verify the final target remains within the workspace;
8. revalidate immediately before mutation.

String-prefix checks alone are insufficient.

`WISP-TS-WS-001` — Provider-originated paths MUST be treated as untrusted.

`WISP-TS-WS-002` — The canonical workspace boundary MUST be enforced after symlink resolution.

`WISP-TS-WS-003` — Opening a workspace MUST not write metadata into that workspace.

### 14.3 Resource tree

The tree is loaded lazily by directory.

The UI state stores:

- expanded directories;
- selected resources;
- active preview;
- per-directory loading state;
- filtering text.

Ignored directories are configurable. Internal WISP application state is stored outside the workspace.

### 14.4 Preview

R1 preview support:

- UTF-8 text;
- Markdown as source or safe rendered Markdown;
- JSON, YAML, TOML, XML, and source text;
- common raster images;
- metadata-only fallback for unsupported or oversized files.

Binary detection and size limits MUST occur before loading an entire file into memory.

---

## 15. Tool Broker

### 15.1 Responsibilities

The Tool Broker:

- owns tool registration;
- validates tool arguments;
- evaluates permission policy;
- creates approval requests;
- invokes the Workspace Gateway or another approved executor;
- returns structured results;
- emits activity entries;
- prevents duplicate or stale execution.

### 15.2 Tool request state

```rust
pub enum ToolCallState {
    Requested,
    Validating,
    WaitingForApproval,
    Executing,
    Completed,
    Denied,
    Cancelled,
    Failed,
}
```

`WISP-TS-TOOL-001` — A tool call MUST have one terminal state.

`WISP-TS-TOOL-002` — The same provider tool-call ID MUST NOT execute more than once.

### 15.3 Initial tool policies

| Tool | Default |
|---|---|
| list resources | allow within workspace |
| read text resource | allow within workspace |
| search resource names | allow within workspace |
| read image/other binary | require explicit context or approval when data may be uploaded |
| propose write | allow; no mutation |
| apply write | approval required |
| delete/move | not exposed in R1 |
| execute process | not exposed in R1 |
| external network | not exposed as WISP tool in R1 |
| outside-workspace access | denied |

Provider network access to GitHub Copilot itself is inherent to the configured provider and is shown in provider status, not presented as a tool approval for every request.

---

## 16. Approval Broker

### 16.1 Approval request

```rust
pub struct ApprovalRequest {
    pub id: ApprovalId,
    pub session_id: SessionId,
    pub operation_id: OperationId,
    pub provider: ProviderIdentity,
    pub action: ApprovalAction,
    pub target: Option<ResourcePath>,
    pub summary: String,
    pub reason: Option<String>,
    pub fingerprint: ApprovalFingerprint,
    pub created_at: OffsetDateTime,
}
```

The fingerprint covers the exact consequential action, including:

- operation;
- tool name;
- target;
- content hash or command arguments;
- applicable policy version.

If any material field changes, the approval is invalid.

### 16.2 Decisions

```rust
pub enum ApprovalDecision {
    AllowOnce,
    AllowForSession,
    Reject,
}
```

Session approval applies only to an explicit policy key, not every request from the session.

`WISP-TS-APP-001` — An approval response MUST be accepted only while its request is pending.

`WISP-TS-APP-002` — An approval for one content hash MUST NOT authorise different content.

`WISP-TS-APP-003` — Application restart invalidates all session-scoped approval grants in R1.

---

## 17. egui desktop UI

### 17.1 Application root

The UI crate implements `eframe::App`.

The root app owns only:

- render-oriented state;
- local widget state;
- a command sender;
- an event receiver;
- a repaint handle;
- read-only projections of application state.

Durable session, provider, workspace, and approval state belong to application services, not widget structs.

### 17.2 Immediate-mode implications

Because `egui` reconstructs widgets each frame, WISP MUST keep persistent state explicitly.[^egui]

State categories:

```rust
pub struct WispUiState {
    pub layout: LayoutState,
    pub resources: ResourcesViewState,
    pub interaction: InteractionViewState,
    pub activity: ActivityViewState,
    pub composer: ComposerState,
    pub dialogs: DialogState,
}

pub struct WispViewModel {
    pub workspace: Option<WorkspaceView>,
    pub session: Option<SessionView>,
    pub provider: ProviderView,
    pub operation: Option<OperationView>,
    pub timeline: Vec<TimelineItemView>,
    pub activity: Vec<ActivityViewEntry>,
}
```

The UI state reducer drains application events at the beginning of each frame.

### 17.3 Layout

Use:

- `TopBottomPanel::top` for the compact header;
- left `SidePanel` for Resources;
- right `SidePanel` for Activity;
- `CentralPanel` for interaction;
- a bottom-aligned composer region within the central panel;
- scrollable session history above the composer.

The Resources panel is expanded by default.  
The Activity panel is collapsed by default.  
The central panel receives remaining width.

The central history is projected as one stable ordered sequence. `TimelineItemView`
contains message, streaming, artefact, progress, interaction, approval, outcome,
and error variants with operation correlation and ordering metadata. Renderers MUST
iterate this sequence once; maintaining separate render passes for each item type
is not permitted because it destroys conversational order.

`WISP-TS-UI-001` — Approval and input artefacts MUST render in the central interaction history.

`WISP-TS-UI-002` — The Activity panel MUST not be required to complete an ordinary operation.

`WISP-TS-UI-006` — Resolved approvals and interactions MUST transition in place to inert outcome cards rather than disappearing from the timeline.

`WISP-TS-UI-007` — The Resources projection MUST retain expanded-node state and expose a true incremental hierarchy; replacing the tree with single-directory Root/Up navigation is insufficient.

### 17.4 Responsive behaviour

At reduced width:

1. collapse Activity automatically;
2. permit Resources collapse;
3. keep composer and pending interaction visible;
4. preserve access to panel toggles.

The UI SHOULD define minimum practical widths but MUST remain resize-safe.

### 17.5 Composer

The composer supports:

- multiline text;
- selected-resource chips showing file name and workspace-relative parent path;
- individual chip removal and an explicit clear-all action;
- send;
- cancel while active;
- provider/model indicator.

The composer is a visually bounded surface aligned with the leading mock-up. The
context row remains visually distinct from the text-entry row. The primary Send
action is trailing and visually dominant; Cancel is adjacent while an operation is
active. Attachment or context affordances MUST NOT imply unrestricted local access.

Keyboard defaults:

- `Enter`: send when not composing multiline input;
- `Shift+Enter`: newline;
- `Esc`: close non-critical popup;
- cancellation requires an explicit button or configured shortcut that cannot be triggered accidentally.

### 17.6 Markdown

Markdown MUST be parsed and rendered through native widgets.

Do not embed arbitrary HTML or a webview.

Required support:

- paragraphs;
- headings;
- lists;
- emphasis;
- inline code;
- fenced code blocks;
- links;
- basic tables where feasible.

Links require explicit user action before opening an external application.

Code blocks must be copyable. Syntax highlighting is optional in R1.

### 17.7 Artefact renderer registry

```rust
pub trait ArtefactRenderer {
    fn kind(&self) -> ArtefactKind;
    fn render(
        &mut self,
        ui: &mut egui::Ui,
        artefact: &UiArtefact,
        actions: &mut Vec<UiAction>,
    );
}
```

Renderers are compiled into the application in R1.

Renderers SHOULD compose small domain artefacts into the richer native cards shown
by the leading mock-up, including a progress/step summary, proposed-content summary,
structured form, file-write proposal, and approval outcome. Composition remains
provider-neutral and MUST NOT execute provider-supplied UI code.

Supported artefacts:

- Markdown;
- Progress;
- Notification;
- Table;
- Form;
- Diagram image/SVG;
- File preview;
- File diff/proposed write;
- Approval.

Unsupported artefacts render a safe fallback card with type, title, and diagnostic detail.

### 17.8 Forms

Form state is keyed by `InteractionId`, not widget position.

Supported controls:

- text field;
- multiline text;
- checkbox;
- integer/number entry;
- single-choice selection;
- optional free-form answer.

Validation occurs:

- during rendering for immediate feedback;
- on submit;
- in the Interaction Broker before returning values to the provider.

### 17.9 Diagrams

R1 accepts:

- pre-rendered raster images;
- sanitized SVG rendered by a native renderer;
- optionally a simple WISP node-edge structure.

R1 MUST NOT execute JavaScript, HTML, Mermaid plug-ins, or provider-supplied native code.

### 17.10 Theming and visual style

Theming is implemented centrally in `theme.rs` in the UI crate by configuring `egui` `Style` and `Visuals`. Widgets MUST NOT hard-code colours that bypass the central theme.

WISP defines three appearance preferences:

- `System`: follow the native operating-system preference when available;
- `Light`: force the WISP light theme;
- `Dark`: force the WISP dark theme.

All modes derive from WISP design tokens layered over built-in `egui` visuals. Tokens
cover typography, spacing, icon sizes, borders, rounding, elevation, panel surfaces,
focus, selection, success, warning, error, pending, and primary actions.

`WISP-TS-UI-003` — The UI MUST implement System, Light, and Dark appearance modes, selectable at runtime without restart.

`WISP-TS-UI-004` — Appearance MUST use one compact, stylish top-panel control that displays the effective or selected mode and opens a three-item System/Light/Dark choice. The selected mode persists through the settings described in section 19.

`WISP-TS-UI-005` — The visual style MUST align recognizably with the leading UI mock-up: compact single-row top bar, hierarchical Resources surface, ordered central operation timeline, bounded composer, semantic Activity timeline, consistent native icons, and restrained card relief. Pixel-perfect reproduction is not required, and no Material component library or web stack may be introduced.

### 17.11 Leading UI reference and component fidelity

The [WISP UI mock-up](../images/ui-mockup.png) is normative for desktop information
architecture, hierarchy, density, grouping, and action placement. Native platform
chrome, font rasterization, exact dimensions, and responsive adaptations may differ.
Safety, accessibility, and explicit capability restrictions take precedence when a
literal mock-up detail conflicts with them.

`WISP-TS-UI-008` — The top bar MUST avoid wrapping into a routine second row at the reference desktop size. Secondary workspace and session actions belong in menus or popovers rather than as a long run of text buttons.

`WISP-TS-UI-009` — Provider status MUST use a human-readable label plus semantic icon or indicator; debug-formatted enum names MUST NOT appear in the ordinary header.

`WISP-TS-UI-010` — Activity rows MUST render structured entry fields semantically. Raw JSON is restricted to an optional diagnostic expansion.

`WISP-TS-UI-011` — The Markdown renderer MUST preserve visible list markers or numbering, emphasis, inline code, fenced code, links, headings, and basic tables required by the functional definition.

`WISP-TS-UI-012` — The application SHOULD use the WISP brand mark in the content header in a form suitable for both effective palettes under System, Light, and Dark modes; the operating-system package icon alone is insufficient branding.

`WISP-TS-UI-013` — Visual regression fixtures MUST exercise the leading desktop composition in System, Light, and Dark modes, plus narrow-width panel collapse and keyboard focus states.

---

## 18. Session persistence

### 18.1 Storage location

Application state is stored in the platform-appropriate user data directory, for example:

```text
<WISP_DATA>/
├── config/
│   └── settings.json
├── state/
│   └── app-state.json
├── sessions/
│   └── <workspace-id>/
│       └── <session-id>/
│           ├── session.json
│           ├── messages.jsonl
│           ├── artefacts/
│           ├── activity.jsonl
│           └── provider.json
├── cache/
│   ├── previews/
│   └── copilot-cli/
└── logs/
```

Exact platform paths are resolved through a platform directory abstraction.

No WISP metadata is written into the selected workspace merely by opening it.

### 18.2 Session record

`session.json` contains:

- schema version;
- WISP session ID;
- workspace identity and last known path;
- title;
- created and updated times;
- active provider;
- default model;
- last operation state;
- provider session reference;
- selected resources;
- UI continuity state that is meaningful across restarts.

`messages.jsonl` contains user-visible messages and stable message IDs.

`activity.jsonl` contains normalised, redacted activity entries.

Large binary artefacts are stored separately and referenced by ID.

### 18.3 Write strategy

- metadata JSON uses atomic replace;
- append-only histories use flush and recovery rules;
- partial trailing JSONL records are ignored and reported;
- mutations are serialised per session;
- schema versions are mandatory.

`WISP-TS-PERS-001` — A persistence failure MUST not cause an approved workspace write to be silently repeated.

`WISP-TS-PERS-002` — Approval results and consequential tool outcomes MUST be persisted before an operation is reported as fully completed where practical.

### 18.4 Provider continuation

The provider file stores:

```json
{
  "provider": "github-copilot",
  "sdkVersion": "1.0.6",
  "modelId": "provider-model-id",
  "providerSessionId": "opaque",
  "updatedAt": "..."
}
```

This file contains no token.

---

## 19. Credentials and settings

Credentials MUST be sourced from:

1. existing Copilot CLI authenticated state;
2. operating-system credential storage;
3. environment variables for development or managed deployment.

Raw credentials MUST NOT be serialised into settings JSON.

Settings include:

- appearance preference (`system`, `light`, or `dark`);
- last workspace;
- recent workspaces;
- panel state;
- selected provider;
- selected model;
- hidden directories;
- preview limits;
- log level;
- optional CLI override;
- telemetry opt-in.

Secret fields are represented only by presence/status in the UI.

---

## 20. Error model

The domain defines typed error categories:

```rust
pub enum WispErrorKind {
    Workspace,
    ProviderUnavailable,
    AuthenticationRequired,
    ProviderProtocol,
    UnsupportedCapability,
    InvalidProviderEvent,
    ToolValidation,
    ToolDenied,
    ToolExecution,
    InteractionCancelled,
    Persistence,
    Configuration,
    Cancelled,
    Internal,
}
```

`WispError` contains:

- kind;
- safe user summary;
- optional next action;
- redacted diagnostic code;
- source-chain retained only in local diagnostics;
- session and operation correlation where relevant.

Provider errors are mapped in `wisp-provider-copilot`.

`WISP-TS-COP-039` — Raw SDK error display is prohibited when it may contain tokens, local paths, or payload content.

---

## 21. Security model

### 21.1 Trust zones

Trusted:

- WISP domain and application core;
- validated internal state;
- workspace boundary enforcement;
- approved tool implementations.

Conditionally trusted:

- provider adapter;
- managed Copilot CLI process;
- OS credential store;
- registered renderers.

Untrusted:

- model output;
- SDK callback payloads;
- tool arguments;
- workspace content;
- external process output;
- provider-generated schemas;
- URLs;
- file paths supplied by the provider.

### 21.2 Required controls

`WISP-TS-SEC-001` — All provider-originated structured data MUST be validated.

`WISP-TS-SEC-002` — All provider-originated file paths MUST pass canonical boundary validation.

`WISP-TS-SEC-003` — Provider-generated text MUST never be executed because it resembles code or a command.

`WISP-TS-SEC-004` — The Copilot child process environment MUST be minimised.

`WISP-TS-SEC-005` — No complete credential, authorization header, or token may appear in logs or activity entries.

`WISP-TS-SEC-006` — External links require explicit user action.

`WISP-TS-SEC-007` — Provider-generated SVG or diagram content MUST be sanitized before native rendering.

`WISP-TS-SEC-008` — Writes use atomic replacement where possible and MUST not follow a newly introduced escape symlink between approval and execution.

### 21.3 Data disclosure

The UI must distinguish:

- selected resources;
- resources read locally by a WISP tool;
- resources or extracted content sent to the remote provider.

R1 MAY use tool-based reads whose results are returned to Copilot. Such operations MUST create activity entries.

WISP MUST not claim that a selected workspace is entirely uploaded.

---

## 22. Activity and observability

### 22.1 Activity entry

```rust
pub struct ActivityEntry {
    pub id: Uuid,
    pub timestamp: OffsetDateTime,
    pub severity: ActivitySeverity,
    pub category: ActivityCategory,
    pub session_id: Option<SessionId>,
    pub operation_id: Option<OperationId>,
    pub provider: Option<ProviderId>,
    pub summary: String,
    pub details: Option<serde_json::Value>,
    pub security_relevant: bool,
}
```

Categories:

- application;
- provider;
- workspace;
- tool;
- approval;
- interaction;
- persistence;
- security;
- diagnostic.

### 22.2 Logging

Use structured `tracing`.

Requirements:

- rolling local log files;
- bounded retention;
- correlation IDs;
- redaction layer;
- provider stdout/stderr captured safely;
- user-visible activity derived from normalised records, not raw log lines.

`WISP-TS-OBS-001` — Hidden reasoning content MUST not be logged.

`WISP-TS-OBS-002` — Full file contents MUST not be logged by default.

`WISP-TS-OBS-003` — Security-relevant approval and write events MUST be durable.

---

## 23. Mock provider

The mock adapter is mandatory.

It supports deterministic scenarios:

- successful streamed answer;
- delayed answer;
- cancellation;
- provider error;
- approval request;
- form request;
- tool request;
- unsupported artefact;
- malformed provider event;
- late event after cancellation.

The mock adapter MUST require no network or credentials.

`WISP-TS-TEST-001` — UI and application acceptance tests MUST run against the mock provider.

---

## 24. Testing strategy

### 24.1 Domain tests

Test:

- identifier and state transitions;
- operation terminal-state invariants;
- approval fingerprinting;
- interaction validation;
- artefact validation;
- error mapping.

### 24.2 Workspace tests

Test:

- absolute path rejection;
- `..` traversal rejection;
- sibling-prefix attacks;
- symlink escape;
- Windows drive/UNC paths where applicable;
- oversized preview;
- binary detection;
- atomic write;
- target changed between approval and execution.

### 24.3 Application tests

Test:

- command-to-event behaviour;
- session creation and switching;
- provider unavailable with local UI still usable;
- approval lifecycle;
- stale approval rejection;
- interaction cancellation;
- operation cancellation;
- event coalescing;
- persistence failure handling.

### 24.4 Copilot adapter tests

Most adapter tests MUST not require a live account.

Use:

- SDK test support where practical;
- mock JSON-RPC streams;
- synthetic session events;
- fake handlers;
- an in-memory `SessionFsProvider`;
- recorded non-secret fixtures.

Test:

- `ClientMode::Empty` is selected;
- correct session configuration;
- event mapping;
- reasoning suppression;
- handler correlation;
- cancellation;
- resume failure fallback;
- unknown event handling;
- error redaction.

### 24.5 Live integration tests

Live tests are opt-in and require explicit credentials.

They validate:

- client startup;
- authentication;
- model listing;
- session creation;
- streamed response;
- cancellation;
- read tool;
- approval bridge;
- clean disconnect.

They MUST be skipped by default in CI unless a protected environment enables them.

### 24.6 UI tests

The immediate-mode UI should move decision logic into testable reducers and view-model builders.

Test:

- Activity collapsed initially;
- Resources visible initially;
- composer remains available;
- approval rendered centrally;
- form validation;
- unsupported artefact fallback;
- resizing state transitions.

Screenshot tests MAY be added but MUST not be the only UI validation.

### 24.7 Required commands

The repository SHOULD provide:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo build --workspace --release
```

A combined `just validate`, `make validate`, or script MAY wrap these commands.

---

## 25. Packaging

### 25.1 Desktop targets

Primary targets:

- Windows x86-64;
- Linux x86-64;
- macOS ARM64.

Additional SDK-supported CLI targets may be added after validation. The Copilot Rust SDK documents bundled CLI support for macOS, Linux, and Windows on x64 and ARM64.[^copilot-bundle]

### 25.2 Packaging contents

A release package includes:

- WISP executable;
- icons and desktop metadata;
- license notices;
- dependency notices;
- bundled Copilot CLI payload managed by the SDK;
- default configuration;
- no user credentials;
- no development fixtures.

### 25.3 Application identity

Use a stable application identifier, for example:

```text
com.company.wisp
```

The app ID determines native persistence paths and desktop registration.

### 25.4 Startup

The UI window SHOULD appear before provider startup completes.

The header shows provider state while the user can browse local resources and prior sessions.

`WISP-TS-PKG-001` — Slow or failed provider startup MUST NOT prevent the native window from becoming usable.

### 25.5 Shutdown

Shutdown order:

1. prevent new operations;
2. confirm or cancel active operation;
3. invalidate pending approvals/interactions;
4. flush WISP session state;
5. disconnect Copilot sessions;
6. stop Copilot client;
7. flush logs;
8. close the window.

A forced timeout is permitted after best-effort cleanup.

---

## 26. Recommended dependency set

The exact set may change through an OpenSpec design decision, but the default is:

```toml
[workspace.dependencies]
eframe = "=0.35.0"
egui = "=0.35.0"
github-copilot-sdk = { version = "=1.0.6", features = ["derive", "bundled-cli"] }

tokio = { version = "1", features = ["rt-multi-thread", "macros", "sync", "fs", "time", "process"] }
async-trait = "0.1"
futures = "0.3"

serde = { version = "1", features = ["derive"] }
serde_json = "1"
schemars = { version = "1", features = ["derive"] }

thiserror = "2"
tracing = "0.1"
tracing-subscriber = "0.3"

uuid = { version = "1", features = ["v4", "serde"] }
time = { version = "0.3", features = ["serde", "formatting", "parsing"] }
directories = "6"

rfd = "0.15"
notify = "8"
image = "0.25"
pulldown-cmark = "0.13"
```

These secondary versions are recommendations, not frozen claims. The implementation MUST resolve and commit them in `Cargo.lock`.

A dependency MUST have a concrete purpose. Large UI or web stacks are not acceptable merely to render one artefact type.

---

## 27. Technical acceptance criteria

### 27.1 Architecture

`WISP-TS-AC-ARCH-001`  
Given the workspace is built,  
when dependency metadata is inspected,  
then only `wisp-provider-copilot` depends on `github-copilot-sdk`,  
and only `wisp-ui-egui` and the desktop composition root depend on `egui`/`eframe`.

`WISP-TS-AC-ARCH-002`  
Given the mock provider is selected,  
when a user opens a workspace and sends a message,  
then no Copilot SDK client or CLI process is required.

### 27.2 Startup

`WISP-TS-AC-COP-001`  
Given valid Copilot credentials are available,  
when the adapter starts,  
then it uses `ClientMode::Empty`, performs a health check, discovers available models, and reports `Ready`.

`WISP-TS-AC-COP-002`  
Given Copilot startup fails,  
when WISP opens,  
then the native window, local workspace browser, stored sessions, and mock provider remain usable.

### 27.3 Streaming and cancellation

`WISP-TS-AC-COP-003`  
Given an active Copilot session,  
when the provider emits message deltas,  
then WISP updates one assistant response incrementally without duplicating the final content.

`WISP-TS-AC-COP-004`  
Given the provider emits reasoning deltas,  
when WISP handles the stream,  
then the reasoning text is neither shown nor persisted.

`WISP-TS-AC-COP-005`  
Given an active operation,  
when the user cancels,  
then WISP calls the provider abort operation, invalidates pending interaction requests, and reaches a local `Cancelled` state within the configured timeout.

### 27.4 Workspace security

`WISP-TS-AC-WS-001`  
Given a provider supplies an absolute path or traversal path,  
when it reaches the workspace gateway,  
then the request is rejected and no file outside the workspace is read or written.

`WISP-TS-AC-WS-002`  
Given a symlink inside the workspace points outside it,  
when the provider attempts to access the target,  
then the canonical-boundary check rejects the request.

### 27.5 Approval

`WISP-TS-AC-APP-001`  
Given Copilot requests a write,  
when no applicable approval exists,  
then the permission or tool handler emits a central approval artefact and no mutation occurs.

`WISP-TS-AC-APP-002`  
Given the user approves a proposed write,  
when the proposed content or target changes before execution,  
then the approval is invalid and WISP requires a new decision.

### 27.6 Structured input

`WISP-TS-AC-INT-001`  
Given Copilot requests a supported form,  
when the user submits valid values,  
then WISP records a user-readable representation and returns validated structured data to the waiting SDK handler.

`WISP-TS-AC-INT-002`  
Given Copilot requests an unsupported elicitation schema,  
when WISP handles it,  
then the application shows a safe explanation and returns cancellation or unsupported status without crashing.

### 27.7 Persistence

`WISP-TS-AC-PERS-001`  
Given a completed WISP session with a Copilot provider reference,  
when the application restarts without Copilot availability,  
then the full WISP-visible history remains readable.

`WISP-TS-AC-PERS-002`  
Given a corrupt session file,  
when WISP starts,  
then other sessions and workspaces remain available and the damaged session is identified.

---

## 28. Initial implementation sequence

The recommended OpenSpec implementation sequence is:

### Phase 1 — Skeleton and boundaries

- create Cargo workspace;
- create crates and dependency rules;
- create domain IDs, errors, commands, and events;
- create `eframe` shell;
- create mock provider;
- establish validation commands.

### Phase 2 — Local workbench

- application coordinator;
- workspace selection;
- resource tree;
- preview;
- local persistence;
- sessions;
- three-region UI;
- activity journal.

### Phase 3 — Interaction core

- streaming message model;
- operation state machine;
- artefact model and renderers;
- interaction broker;
- approval broker;
- mock scenarios.

### Phase 4 — Copilot adapter

- SDK client lifecycle;
- `ClientMode::Empty`;
- authentication status;
- model discovery;
- session creation;
- event streaming;
- cancellation;
- error mapping.

### Phase 5 — Controlled tools

- session filesystem provider;
- typed read/list tools;
- proposed write artefact;
- write approval;
- atomic application;
- activity records.

### Phase 6 — Structured callbacks

- `PermissionHandler`;
- `ElicitationHandler`;
- `UserInputHandler`;
- session hooks;
- form renderer and validation.

### Phase 7 — Hardening and packaging

- security tests;
- corruption recovery;
- timeouts and shutdown;
- redaction;
- installer/package;
- live opt-in Copilot tests;
- complete requirement traceability.

The implementation agent SHOULD create separate OpenSpec changes for major phases rather than one unbounded change, unless the project intentionally performs one controlled end-to-end generation run.

---

## 29. Required design decisions before implementation

The OpenSpec design for the initial implementation must explicitly decide:

1. exact Rust workspace members;
2. application data directory implementation;
3. UI-to-runtime channel types and capacities;
4. event delta coalescing strategy;
5. session serialisation format;
6. atomic-write implementation per platform;
7. symlink/junction boundary strategy;
8. native folder-dialog crate;
9. Markdown rendering implementation;
10. SVG or diagram rendering implementation;
11. child-process environment allowlist;
12. authentication user flow;
13. Copilot CLI extraction/cache location;
14. timeout values;
15. log retention;
16. approval fingerprint construction;
17. context-size strategy when recreating Copilot sessions.

A design may change recommended secondary crates, but it may not violate the normative boundaries in this document.

---

## 30. Prohibited shortcuts

The implementation MUST NOT:

- call the Copilot SDK from an `egui` widget;
- use `ApproveAllHandler` in production;
- run with `ClientMode::CopilotCli`;
- hand Copilot unrestricted direct filesystem access;
- expose a generic shell tool in R1;
- trust provider-generated paths;
- treat Copilot Canvas as the WISP UI protocol;
- show or persist reasoning events;
- persist GitHub tokens in WISP JSON files;
- place canonical session history only in Copilot state;
- write WISP metadata into a workspace merely because it was opened;
- block the UI thread waiting for provider, filesystem, or approval work;
- implement an internal HTTP server without an approved architecture change;
- introduce a browser or webview solely to render Markdown, forms, or diagrams;
- silently enable provider memory or infinite sessions;
- accept unknown provider events as control instructions;
- allow an approved request to mutate after approval.

---

## 31. Traceability to the functional definition

The following technical areas primarily support these functional groups:

| Technical area | Functional groups |
|---|---|
| egui shell and layout | `WISP-FR-UI-*`, `WISP-QA-UI-*` |
| application coordinator | `WISP-FR-APP-*`, `WISP-FR-SES-*` |
| workspace gateway | `WISP-FR-WS-*`, `WISP-FR-RES-*`, `WISP-FR-CTX-*` |
| provider adapter | `WISP-FR-PROV-*`, `WISP-FR-AGENT-*` |
| artefact registry | `WISP-FR-ART-*` |
| tool broker | `WISP-SEC-TOOL-*`, `WISP-FR-TOOL-*` |
| approval broker | `WISP-SEC-APP-*` |
| activity journal | `WISP-FR-ACT-*` |
| persistence | `WISP-FR-PERS-*`, `WISP-QA-PERS-*` |
| error model | `WISP-FR-ERR-*` |
| credential service | `WISP-SEC-CRED-*` |

The OpenSpec design and task plan MUST retain requirement identifiers in its traceability.

---

## 32. References

[^copilot-sdk]: GitHub, *GitHub Copilot SDK for Rust — architecture and API overview*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/
[^copilot-rust]: GitHub, *GitHub Copilot SDK for Rust prerequisites*, https://github.com/github/copilot-sdk/blob/main/rust/README.md
[^egui]: `egui` project, *egui 0.35.0 documentation — understanding immediate mode*, https://docs.rs/egui/0.35.0/egui/
[^eframe]: `egui` project, *eframe 0.35.0 documentation*, https://docs.rs/eframe/0.35.0/eframe/
[^client-mode]: GitHub, *ClientMode documentation*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/mode/enum.ClientMode.html
[^copilot-options]: GitHub, *ClientOptions documentation*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/struct.ClientOptions.html
[^copilot-bundle]: GitHub, *Embedded CLI and supported platforms*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/#embedded-cli
[^copilot-auth]: GitHub, *Copilot SDK authentication*, https://github.com/github/copilot-sdk/blob/main/docs/auth/README.md
[^copilot-models]: GitHub, *Typed RPC model listing and session model management*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/
[^copilot-streaming]: GitHub, *Rust SDK streaming events*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/#streaming
[^session-fs]: GitHub, *Session filesystem provider*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/session_fs/
[^copilot-tools]: GitHub, *Rust SDK typed tool registration*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/#tool-registration
[^copilot-handlers]: GitHub, *Rust SDK handler traits and permission handling*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/#handler-traits
[^copilot-elicit]: GitHub, *Rust SDK elicitation and user-input handlers*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/#elicitation
[^copilot-hooks]: GitHub, *Rust SDK session hooks*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/#session-hooks
[^copilot-infinite]: GitHub, *Infinite sessions and memory configuration*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/#infinite-sessions
[^copilot-canvas]: GitHub, *Experimental Canvas module*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/canvas/
[^copilot-telemetry]: GitHub, *Copilot SDK telemetry configuration*, https://docs.rs/github-copilot-sdk/1.0.6/github_copilot_sdk/#telemetry
