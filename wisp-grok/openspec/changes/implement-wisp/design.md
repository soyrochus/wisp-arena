## Context

`wisp-grok` currently contains only an empty `openspec/` tree. The authoritative inputs are `foundation/wisp-functional-definition.md` (v0.1.0) and `foundation/wisp-technical-specification.md` (v0.1.0). These documents define WISP R1 as a native desktop AI workbench for knowledge workers that keeps the user in control of a single explicitly-selected local workspace, uses WISP-owned persistent sessions, presents a provider-neutral interaction model, integrates GitHub Copilot as the first concrete provider plus a mock, exposes only controlled local tools, requires explicit approval for consequential actions, and maintains an inspectable activity record.

Key constraints from the foundations:
- The selected workspace must never be polluted with WISP metadata on open/browse.
- All provider output, paths, tool arguments, and callbacks are untrusted.
- Provider-specific types and behaviour must stay inside the adapter crate.
- The UI (eframe/egui) thread must stay responsive; heavy work is asynchronous.
- WISP history and preferences must be readable even when the provider, CLI, credentials, or continuation state are unavailable.
- Only the `wisp-provider-copilot` crate may depend on the Copilot SDK.
- Only UI and desktop crates may depend on egui/eframe.
- `wisp-domain` depends on nothing else in the workspace.

Validated baseline (per tech spec §4 and §26): Rust 1.94+, edition 2024, eframe/egui =0.35.0, github-copilot-sdk =1.0.6 (features: derive, bundled-cli), Tokio 1.x with selected features, and the listed secondary crates. Cargo.lock is committed input.

The implementation will strictly respect the crate boundaries, security model, and R1 scope described in both foundation documents.

## Goals / Non-Goals

**Goals:**

- Deliver every mandatory WISP R1 capability (functional definition §24.1) and pass all critical acceptance scenarios (§25).
- Enforce the exact dependency graph and architectural principles in the technical specification (§5, §8).
- Keep every provider-originated local access behind WISP validation, policy, approval, activity recording, and path-boundary enforcement.
- Provide a responsive native desktop UI whose language and controls are appropriate for non-programmer knowledge workers.
- Preserve complete, canonical WISP history and preferences in platform application-data directories with atomic, versioned, corruption-tolerant storage.
- Make provider failures, cancellations, stale events, unsupported capabilities, and damaged local state recoverable and testable with the mock provider.
- Produce a complete, self-contained Cargo workspace under wisp-grok only that passes the mandatory validation command (fmt + clippy -D warnings + test + release build).
- Retain requirement identifiers (WISP-FR-*, WISP-TS-*, WISP-QA-*, WISP-SEC-*) for traceability in tests and conformance.

**Non-Goals:**

- Any IDE, source editor, terminal emulator, Git client, or workflow orchestration features.
- Unrestricted local commands, browser automation, delete/move tools, generic network tools, or access outside the active workspace.
- Dynamic renderer plug-ins, provider-supplied executable UI, Copilot Canvas as the artefact protocol, or display/persistence of hidden reasoning.
- Multiple simultaneous active operations or multiple providers in one operation.
- Remote workspaces or multi-user operation.
- Native high-fidelity rendering of PDF, DOCX, XLSX, PPTX, or full office formats.
- Copilot memory, infinite sessions, remote sessions, or persisted workspace-wide approval policies.
- Changes to foundation/ or any file outside wisp-grok/.

## Decisions

### 1. Enforce a strict, dependency-checked Cargo workspace

The workspace members are exactly:
- apps/wisp-desktop (composition root)
- crates/wisp-domain (no WISP crate deps)
- crates/wisp-application
- crates/wisp-workspace
- crates/wisp-persistence
- crates/wisp-provider-copilot (only crate depending on github-copilot-sdk)
- crates/wisp-provider-mock
- crates/wisp-ui-egui (plus desktop root depend on egui/eframe)

An automated boundary check (inspired by codex's check scripts) will be added and run in validation to enforce WISP-TS-ARCH-001–006, 011. A single monolithic crate was rejected because it would make SDK and UI leakage undetectable and would violate the explicit separation rules.

### 2. Model all core concepts with provider-neutral strongly-typed IDs in wisp-domain

Use newtype UUID wrappers for WorkspaceId, SessionId, OperationId, MessageId, ArtefactId, ApprovalId, InteractionId, ToolCallId, ActivityId, etc. ResourcePath is a validated workspace-relative type. Provider and model identities are explicit strings; opaque provider continuation refs live only inside ProviderSessionRef.

OperationState machine permits exactly one terminal transition and automatically invalidates pending approvals and interactions. All public types are WISP-owned; raw SDK values are translated inside the adapter only. This satisfies WISP-TS-PROV-001–003 and prevents provider vocabulary from leaking into persisted state or the UI contract.

### 3. Separate UI commands from asynchronous application events with bounded channels

The eframe UI thread sends AppCommand values over a bounded (256) cross-thread channel. A Tokio multi-thread runtime (owned by the desktop root) owns the application coordinator, processes commands, and emits AppEvent values over a bounded (1024) channel. The UI drains events at frame start and renders from immutable projections plus local widget state. Producers request repaint via a thread-safe handle.

Text deltas are coalesced (max 16 ms or 4 KiB). Control events (status, approval, terminal, error) are never coalesced and exert back-pressure. This choice satisfies WISP-TS-ARCH-003, 012–014 and keeps the UI responsive while bounding memory.

### 4. Enforce exactly one active operation application-wide

The application coordinator owns a single-operation guard. Attempts to submit while busy are rejected with clear state. Cancellation moves through Cancelling, invalidates pending requests, stops local tool dispatch, requests provider abort, and reaches Cancelled within a bounded timeout (target 5 s) even if the provider does not acknowledge. Late events are logged diagnostically but ignored for state change. This matches functional definition R1 and simplifies approval correlation and shutdown (WISP-FR-OP-*, WISP-TS-COP-020–021).

### 5. Centralize all workspace access behind a canonical path policy and gateway

All resource operations go through WorkspaceGateway + ResourcePath. Validation rejects absolute paths, .. traversal, malformed names, and (after symlink resolution) any target outside the workspace root. Containment is re-checked immediately before any mutation. Reads are size- and type-limited. The tree is lazily expanded; external changes are signalled via notify (best-effort) with explicit refresh as the reliable path. Opening/browsing a workspace performs no writes into it (WISP-TS-WS-001–003, WISP-FR-WS-*).

rfd is used for native directory dialogs. Prefix checks alone were rejected; canonical + post-resolution checks are required.

### 6. Use immutable write proposals + atomic apply with fingerprinting

wisp_propose_write produces a structured file-change artefact (target, proposed content, optional base digest, proposal fingerprint) and performs no mutation. The approval fingerprint binds operation id, tool, target, proposal digest, and policy version. On apply, the gateway re-validates the current target state; a mismatch invalidates the approval. AtomicWriter trait isolates same-dir temp + rename + fsync + dir sync. This satisfies WISP-TS-SEC-008, WISP-TS-APP-002 and gives the user a safe before/after preview.

### 7. Persist canonical WISP state with versioned atomic/append formats outside the workspace

Use the directories crate for stable app identification and platform data/cache/log roots. Settings and app-state use atomic JSON replacement. Each session owns:
- session.json (versioned metadata)
- messages.jsonl and activity.jsonl (append-only)
- artefacts/ directory
- provider.json (opaque, no tokens)

Writers are per-session; replay tolerates and reports only a trailing incomplete record. Schema migration is explicit by version; one corrupt session is isolated without affecting others. JSON/JSONL chosen for R1 inspectability and append nature (WISP-TS-PERS-001–002).

### 8. Keep the GitHub Copilot provider strictly confined in its adapter crate

Pin exactly 1.0.6 + derive + bundled-cli. Always start with ClientMode::Empty. The adapter manages the SDK client and the bundled CLI process (working dir and cache under WISP app dirs). Child environment is an explicit allow-list (platform + selected GitHub auth vars only). No ambient PATH Copilot, no ClientMode::CopilotCli, no persisted raw tokens in WISP files.

Startup, health, discovery, and shutdown are all bounded and cancellable. Authentication prefers existing CLI login / OS credential store, then env vars. Reasoning events are dropped before they reach WISP state. This satisfies the entire WISP-TS-COP-* section and prohibited shortcuts (§30).

### 9. Perform bounded history/context recreation on provider session resume

When a new provider session is needed, supply the current request + explicit selected resources + a bounded prefix of recent visible WISP history (≤20 entries, ≤32 KiB, oldest first). Full history is never auto-replayed. The fact that a new provider session was created is recorded visibly. This prevents surprising disclosure and keeps context bounded (WISP-TS-COP-011–015).

### 10. Route all provider tool and filesystem requests through WISP-owned brokers

The adapter only translates requests into WISP domain calls and registers the required handlers (Permission, Elicitation, UserInput, SessionFsProvider). The Tool Broker owns validation, policy, execution, activity recording, and approval correlation. R1 tools: list_resources, read_resource, search_resources, propose_write, apply_approved_write. Binary reads require explicit context or approval. No delete, move, exec, or outside-workspace tools (WISP-TS-TOOL-*, WISP-TS-COP-022–036).

Provider direct FS access and ApproveAllHandler are prohibited.

### 11. Broker approvals and structured interactions asynchronously with exact correlation

All requests carry stable WISP IDs plus session/operation/provider/request correlation. Brokers own the one-shot response channels; handlers await without blocking UI or OS threads. Approvals support reject / allow-once / allow-for-session (keyed narrowly and in-memory only for R1). Changed or stale proposals invalidate prior approvals. Forms support a safe R1 JSON Schema subset and re-validate on submit; unsupported return explicit unsupported/cancel (WISP-TS-APP-001–003).

Brokers ensure requests appear in central history and survive provider loss.

### 12. Render artefacts with a native, compiled, validated registry only

wisp-ui-egui maintains a registry of renderers by WISP artefact kind. Markdown via pulldown-cmark → native widgets; images via the image crate; limited safe SVG via sanitizer + rasterizer. No HTML, webview, JS, provider Canvas, or executable UI. Unknown/invalid artefacts show a safe diagnostic. Form state is isolated by InteractionId. This satisfies native-only requirement and WISP-FR-ART-*, WISP-TS-UI-*.

### 13. Drive desktop layout and accessibility from central state reducers

Header always shows workspace, session, provider/model, status, actions, panel toggles, settings, and immediate theme switch. Default: Resources expanded, Activity collapsed. Narrow windows collapse Activity first while keeping composer + pending actions usable. Themes are central and applied immediately. Keyboard reachability, visible focus, and unambiguous approval keys are required. Reducer tests are primary for UI logic.

### 14. Separate durable activity from bounded redacted diagnostics

Every observable event (provider, workspace, tool, approval, interaction, persistence, security, operation) becomes a normalized ActivityEntry with correlation IDs. Security-relevant outcomes persist with the session. tracing-subscriber writes rolling redacted logs (7 files × 10 MiB). Secrets, auth headers, full file bodies, and reasoning content are dropped before sinks. Reasoning is never rendered or persisted; it may only affect a generic status (WISP-TS-OBS-*, WISP-TS-COP-019).

### 15. Validate with deterministic mock coverage plus opt-in live tests

Domain, workspace, application, persistence, adapter (mocked protocol), and UI-reducer tests cover the requirement matrix. The mock provider supplies deterministic streaming, delay, cancellation, failure, approval, form, tool, unsupported-artefact, and late-event scenarios with zero credentials or network. Live Copilot tests are #[ignore] by default and require explicit protected credentials. CI runs the full validation suite plus boundary and traceability checks.

### 16. Package with provider startup decoupled from first paint

Targets: Windows x86-64, Linux x86-64, macOS ARM64. Packages include the binary, icons, notices, default config, and the SDK-bundled CLI payload. The native window and all local/mock functionality are usable before Copilot startup completes. Shutdown sequence: stop new work, cancel active op, invalidate callbacks, flush state, disconnect, flush logs, bounded exit (WISP-TS-PKG-*).

## Risks / Trade-offs

- [Pinned 2026-era dependency versions may shift before completion] → Exact-pin the principals listed in the tech spec, isolate secondaries, compile incrementally, and require an explicit change for baseline updates.
- [Cross-platform path canonicalization and atomic rename have platform quirks (Windows junctions, locked files)] → Hide behind traits, use adversarial per-target fixtures, fail closed.
- [Bounded event channels can cause back-pressure under very fast streams] → Reserve capacity for control events, coalesce only text deltas, instrument and test saturation paths.
- [JSONL tails can be incomplete on crash] → Stable IDs, per-writer serialization, tolerate only trailing partial record, make replay idempotent.
- [Allow-for-session scope can be misread as permanent] → Narrow keying + plain-language display, never persist grants across restarts, always re-fingerprint.
- [Copilot SDK/CLI may surface unexpected capabilities] → ClientMode::Empty + explicit registration + minimized env + fail-closed unknown handling.
- [Native artefact rendering will be less rich than web views] → Support the documented R1 subset with readable fallbacks; do not introduce executable content.
- [Bounded history recreation may feel incomplete to users] → Record the bounded context supplied and make creation of a fresh provider session visible.
- [Single active operation is a usability limit] → Document the limit; preserve ownership so future change can relax it.
- [Bundled CLI increases package size] → Leverage SDK extraction/caching, expose version and status diagnostically.

## Migration Plan

1. Bootstrap the Cargo workspace, all crates, pinned dependencies, boundary checks, and top-level validation commands (fmt/clippy/test/build). Add domain IDs, errors, and basic contracts.
2. Implement the eframe shell, mock provider, application coordinator, workspace gateway + policy, basic persistence, sessions, and activity journal. Validate local-only scenarios.
3. Add operation model, streaming, artefact types, interaction/approval brokers, and controlled tools against the mock.
4. Implement the confined Copilot adapter (lifecycle, auth, models, streaming, handlers, redaction). Keep live tests opt-in.
5. Harden security (path, approval fingerprint, corruption, cancellation, shutdown), add remaining renderers, settings, packaging, and full traceability. Run complete validation on all targets.

All work stays inside wisp-grok and follows the crate boundaries and foundation documents exactly.
