## Why

WISP needs an implementation-ready contract for its first release: a native, workspace-bound desktop AI workbench that is accessible to knowledge workers while keeping local agency, data disclosure, and consequential actions under host control. The functional definition and GitHub Copilot technical specification provide that foundation; this change turns them into traceable OpenSpec capabilities that Codex can implement without importing provider-specific behavior into the product model.

## What Changes

- Build the WISP R1 native desktop application in Rust with `egui`/`eframe`, using the required compact header and three-region workbench layout.
- Add safe local workspace selection, lazy resource browsing, filtering, preview, and explicit message-context selection without writing WISP metadata into the workspace.
- Add WISP-owned sessions, messages, artefacts, operation records, activity, preferences, and corruption-tolerant local persistence outside selected workspaces.
- Add provider-neutral domain and application contracts, a deterministic mock provider, and a confined GitHub Copilot adapter using the validated SDK baseline and `ClientMode::Empty`.
- Add streamed operations, bounded event delivery, cancellation, one-operation concurrency, typed errors, and clean startup/shutdown behavior.
- Add validated native renderers for Markdown, progress, notifications, tables, forms, diagrams, file proposals, and approvals, with safe fallbacks.
- Add WISP-controlled workspace tools, canonical path enforcement, proposed-write handling, atomic writes, and exact-action approval decisions.
- Add structured interaction and approval brokers that correlate responses to the originating provider, session, and operation.
- Add chronological, redacted activity and diagnostic records without exposing hidden reasoning, secrets, or full file contents by default.
- Add ordinary-user settings, secure credential sourcing, runtime light/dark themes, privacy disclosures, and provider-capability-aware controls.
- Add dependency-boundary checks, deterministic mock acceptance coverage, security and recovery tests, release validation, and native packaging for the supported desktop targets.
- Explicitly defer IDE/editor features, unrestricted commands, remote workspaces, arbitrary plug-ins or executable provider UI, concurrent agents, browser automation, provider memory/infinite sessions, and native office-document editing beyond R1.

## Capabilities

### New Capabilities

- `desktop-workbench`: Native application shell, header, responsive three-region layout, composer, themes, keyboard access, and non-technical presentation.
- `workspace-resources`: Workspace lifecycle, boundary enforcement, hierarchical browsing, filtering, preview, refresh, and explicit context selection.
- `sessions-persistence`: WISP-owned session lifecycle, canonical history, provider continuation references, preferences, atomic storage, migration, and recovery.
- `provider-runtime`: Provider-neutral contracts, provider registry, mock provider, GitHub Copilot lifecycle, authentication, model discovery, event mapping, and capability handling.
- `agent-operations`: Message submission, streaming, operation state, concurrency, cancellation, late-event handling, and typed user-facing failures.
- `structured-artefacts`: Safe validated Markdown, progress, notification, table, form, diagram, preview, diff, and unsupported-artefact rendering.
- `controlled-tools`: Tool Broker, typed tool schemas, session filesystem delegation, read/list/search tools, proposed writes, atomic mutation, and workspace path security.
- `approvals-interactions`: Approval Broker, exact-action fingerprints, allow/reject scopes, structured elicitation and questions, validation, correlation, and invalidation.
- `activity-observability`: User-inspectable activity, structured diagnostics, correlation, redaction, bounded retention, timing, and the hidden-reasoning boundary.
- `settings-security`: Graphical preferences, provider/model configuration, credential handling, trust-zone controls, remote-processing disclosure, and safe link/data behavior.
- `packaging-validation`: Cargo workspace boundaries, frozen dependency baseline, automated conformance/security tests, clean lifecycle validation, and native release packaging.

### Modified Capabilities

None. The OpenSpec repository contains no existing capability specifications.

## Impact

- Introduces the complete Rust Cargo workspace: domain, application, workspace, persistence, provider adapters, native UI, desktop composition root, fixtures, conformance tests, and integration tests.
- Adds pinned Rust 2024 dependencies led by Rust 1.94+, `eframe`/`egui` 0.35.0, GitHub Copilot SDK 1.0.6 with bundled CLI support, Tokio 1.x, and purpose-specific serialization, logging, filesystem, dialog, preview, and Markdown crates; `Cargo.lock` becomes committed input.
- Adds local application-data, cache, and log formats while preserving the selected workspace as user-owned data with no implicit WISP metadata writes.
- Integrates a managed Copilot CLI process and remote GitHub Copilot service behind a provider adapter; the mock provider and local workbench remain usable without network access or credentials.
- Establishes security-sensitive contracts for filesystem confinement, environment minimization, validation, approval integrity, credential redaction, disclosure tracking, and suppression of provider reasoning content.
- Delivers the mandatory WISP R1 profile and critical acceptance scenarios from the functional definition, plus the architecture and technical acceptance criteria from the GitHub Copilot implementation specification.
