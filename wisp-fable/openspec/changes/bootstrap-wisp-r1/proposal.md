# Bootstrap WISP R1

## Why

WISP does not exist yet as code. Two foundation documents — `foundation/wisp-functional-definition.md` (product behaviour, requirement IDs `WISP-FR-*`, `WISP-SEC-*`, `WISP-QA-*`) and `foundation/wisp-technical-specification.md` (Rust/egui/Copilot architecture, requirement IDs `WISP-TS-*`) — define the complete R1 profile. This change turns those documents into the initial OpenSpec capability set and an implementation plan for the first executable milestone (WISP R1): a native Rust desktop AI workbench for knowledge workers, built with egui/eframe and the GitHub Copilot SDK.

## What Changes

- Create the entire WISP R1 application from scratch inside this project root (`wisp-fable`): a Cargo workspace with domain, application, workspace, persistence, provider (Copilot + mock), and egui UI crates, plus a desktop composition root.
- Deliver every R1-mandatory capability from the functional definition §24.1: three-region desktop layout with compact header, workspace selection and boundary enforcement, resource tree with filtering and preview, explicit resource context selection, persistent WISP-owned sessions, one real provider (GitHub Copilot via the official Rust SDK, `ClientMode::Empty`), a mock provider for development and tests, streaming responses, cancellation, structured artefacts (Markdown, progress, notification, form, approval), controlled list/read/write tools, approval-before-write, an activity journal, and out-of-workspace local persistence.
- Deliver light and dark appearance with a header toggle, in a visual style resembling Material Design (`WISP-FR-UI-010..012`, `WISP-QA-UI-003`).
- Enforce the security model: workspace path-boundary validation after symlink resolution, untrusted provider input, approval fingerprinting, credential redaction, reasoning-event suppression, minimised child-process environment.
- Establish the frozen dependency baseline (Rust 1.94+, egui/eframe 0.35.0, github-copilot-sdk 1.0.6, Tokio 1.x) with committed `Cargo.lock` and the validation commands (`fmt`, `clippy -D warnings`, `test`, release build).
- Explicitly deferred (functional definition §24.3): multiple concurrent operations, command execution, delete/move tools, plug-ins, remote workspaces, office-document rendering, Git views, provider comparison, Copilot memory/infinite sessions/Canvas.

## Capabilities

### New Capabilities

- `app-shell`: native eframe window, compact header (workspace/session/provider/model/status/controls), three-region layout, responsive collapse rules, light/dark theme with header toggle and Material-resembling style, startup/shutdown lifecycle.
- `workspace-management`: workspace selection via native dialog, boundary definition and non-pollution guarantees, recent workspaces, switching/closing, refresh and change detection.
- `resource-browser`: lazy hierarchical resource tree, name/path filtering, safe preview (text, Markdown, structured text, images, metadata fallback), explicit context selection attached to messages.
- `session-management`: WISP-owned persistent sessions — create, select, rename, delete; provider/model recorded per operation; history survives provider loss.
- `provider-neutral-core`: provider-neutral domain model (IDs, `AgentProvider`/`AgentSession` contracts, `AgentEvent`, `OperationState`, capabilities), provider registry, and the mandatory deterministic mock provider.
- `copilot-provider`: GitHub Copilot adapter — SDK client lifecycle in `ClientMode::Empty`, authentication states, model discovery, session create/resume, streaming and event mapping, reasoning suppression, cancellation, session-filesystem delegation, permission/elicitation/user-input handlers, hooks, error redaction.
- `agent-conversation`: composer and message submission with resource context, operation state machine with single-active-operation limit, streaming display, cancellation, operation status visibility.
- `artefact-rendering`: validated structured artefacts rendered natively — Markdown, progress, notification, table, form (with validation), diagram/image, file preview/diff, approval; safe fallback for unsupported artefacts.
- `tool-execution`: Tool Broker with the R1 tool set (`wisp_list_resources`, `wisp_read_resource`, `wisp_search_resources`, `wisp_propose_write`, `wisp_apply_approved_write`), argument validation, workspace-gateway execution, path policy, structured results.
- `approval-workflow`: Approval Broker — approval artefacts in the central surface, allow-once/allow-for-session/reject, fingerprint integrity, invalidation on change/cancel/restart.
- `activity-transparency`: activity journal with ordered, categorised, redacted entries for provider state, file access, tools, approvals, errors and timing; no hidden-reasoning claims.
- `persistence-and-settings`: local persistence outside the workspace (settings, app state, per-session records with atomic/append strategies, schema versions, corruption isolation), user preferences including theme, credential handling rules.

### Modified Capabilities

None — this is the first change; no specs exist yet.

## Impact

- **Code**: new Cargo workspace under the project root — `apps/wisp-desktop` plus crates `wisp-domain`, `wisp-application`, `wisp-workspace`, `wisp-persistence`, `wisp-provider-copilot`, `wisp-provider-mock`, `wisp-ui-egui`. All new; nothing existing is modified.
- **Dependencies**: pinned egui/eframe 0.35.0, github-copilot-sdk 1.0.6 (`derive`, `bundled-cli`), Tokio 1.x, plus the recommended secondary set (serde, thiserror, tracing, uuid, time, directories, rfd, notify, image, pulldown-cmark). `Cargo.lock` committed.
- **External systems**: GitHub Copilot service via the SDK-managed CLI (JSON-RPC over stdio); requires enterprise-approved Copilot credentials for live use. Mock provider needs no network or credentials; all acceptance tests run against it.
- **Platforms**: Windows x86-64, Linux x86-64, macOS ARM64.
- **Conformance target**: all functional-definition R1-mandatory items (§24.1), critical acceptance scenarios AC-001..AC-012, and technical acceptance criteria `WISP-TS-AC-*`; no violation of any MUST NOT or prohibited shortcut (§30).
