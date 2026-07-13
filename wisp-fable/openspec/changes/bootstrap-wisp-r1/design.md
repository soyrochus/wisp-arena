# Design — Bootstrap WISP R1

## Context

WISP is a native desktop AI workbench for non-technical knowledge workers: a workspace-bound resource browser, a persistent conversational surface with structured artefacts, host-controlled tools, explicit approvals, and an inspectable activity journal. Two foundation documents govern this change and remain authoritative:

- `foundation/wisp-functional-definition.md` — product behaviour (`WISP-FR-*`, `WISP-SEC-*`, `WISP-QA-*`), the R1 profile (§24), and critical acceptance scenarios AC-001..AC-012.
- `foundation/wisp-technical-specification.md` — the Rust/egui/Copilot architecture (`WISP-TS-*`), frozen dependency baseline, security model, testing strategy, and prohibited shortcuts (§30).

This repository (`wisp-fable`) is empty of code. Everything is greenfield; the design's job is to fix the technical decisions the tech spec leaves open (§29) and sequence the build.

## Goals / Non-Goals

**Goals:**

- A working WISP R1: every mandatory capability of functional definition §24.1, passing AC-001..AC-012 and the `WISP-TS-AC-*` criteria.
- Strict architectural boundaries: SDK types confined to the Copilot adapter; egui confined to the UI crate and composition root; no blocking work on the UI thread.
- Security model enforced in code and tests: canonical workspace boundary after symlink resolution, untrusted provider input, approval fingerprinting, redaction, `ClientMode::Empty`.
- Light/dark theming with a header toggle and a Material-resembling minimalist visual style (`WISP-FR-UI-010..012`, `WISP-QA-UI-003`, `WISP-TS-UI-003..005`).
- Full test pyramid against the mock provider; live Copilot tests opt-in only.

**Non-Goals:**

- Anything in functional definition §24.3 (deferred list): concurrent operations, command execution, delete/move tools, plug-ins, remote workspaces, office rendering, Git views, semantic indexing, provider arenas.
- Copilot memory, infinite sessions, Canvas, remote telemetry export (all disabled in R1).
- Web/browser/Tauri/Electron technology of any kind, or an internal HTTP server.
- Pixel-perfect Material Design or a Material component library.

## Decisions

### D1. Cargo workspace layout — as recommended by tech spec §7

Adopt the recommended structure verbatim: `apps/wisp-desktop` (composition root) plus `crates/wisp-domain`, `wisp-application`, `wisp-workspace`, `wisp-persistence`, `wisp-provider-copilot`, `wisp-provider-mock`, `wisp-ui-egui`. Dependency directions are enforced by the crate graph itself (e.g. `wisp-domain` has no egui/SDK/tokio-dependency; only `wisp-provider-copilot` depends on `github-copilot-sdk`; only `wisp-ui-egui` and `wisp-desktop` depend on egui/eframe). A CI check (`cargo tree` assertion in a test or script) guards `WISP-TS-ARCH-001`/`-011` and `WISP-TS-AC-ARCH-001`. *Alternative considered*: fewer crates (single lib with modules) — rejected because module boundaries cannot be compiler-enforced, which the spec explicitly requires.

### D2. Runtime and channel model

One dedicated Tokio multi-thread runtime owned by the composition root, started before `eframe::run_native` and shut down after the window closes. Communication:

- UI → runtime: bounded `tokio::sync::mpsc` channel of `AppCommand` (capacity 256); UI sends via `try_send` and surfaces backpressure as a visible "busy" state rather than blocking.
- Runtime → UI: bounded `crossbeam-channel` (capacity 1024) of `AppEvent`, drained non-blockingly at the start of each `update()` frame; the runtime calls `egui::Context::request_repaint()` after posting events (`WISP-TS-ARCH-014`).
- Text deltas are coalesced in the application coordinator: deltas for the same operation are merged if the UI channel is more than half full, and always flushed on `MessageCompleted` (`WISP-TS-ARCH-013`).

*Alternative considered*: `std::sync::mpsc` for events — crossbeam chosen for `try_iter` ergonomics and multi-producer support from runtime tasks.

### D3. Persistence format — JSON + JSONL files, no database

Per tech spec §18: platform data directory resolved via the `directories` crate (`ProjectDirs::from("com", "wisp", "wisp")`). `settings.json` and `app-state.json` and per-session `session.json` use atomic replace (write temp file in same directory, fsync, rename). `messages.jsonl` and `activity.jsonl` are append-only with flush-on-record; a partial trailing line is ignored and reported on load (`WISP-QA-PERS-002`). Every file carries a `schemaVersion` field; R1 loaders reject newer versions with a clear compatibility error (`WISP-QA-PERS-003`). Serialisation via serde. *Alternative considered*: SQLite — rejected for R1: adds a native dependency and migration machinery without a query need; the spec's layout is file-oriented and human-inspectable.

### D4. Workspace boundary enforcement

`wisp-workspace::path_policy` implements the eight-step rule of tech spec §14.2. Implementation: reject absolute/empty/prefixed inputs syntactically, normalise separators, reject `..` components, then join to the canonicalised workspace root and canonicalise the deepest existing ancestor of the target, verifying it stays under the root (this catches symlink/junction escape for both existing and to-be-created paths). Revalidation runs again immediately before any mutation inside `write_atomic`, which also refuses to follow a symlink introduced after approval (`WISP-TS-SEC-008`). Windows drive/UNC and junction cases get dedicated tests. String-prefix comparison alone is never used.

### D5. Approval fingerprint construction (tech spec §29.16)

`ApprovalFingerprint = SHA-256` over the canonical serialisation of: operation ID, tool name, normalised target path, content hash (SHA-256 of proposed bytes) or argument list, and policy version. Session-scoped grants are keyed by `(action class, target path)` — not by fingerprint — but each execution still requires the fingerprint of the pending request to match its approval (`WISP-TS-APP-002`). All grants live in the Approval Broker (WISP-owned, `WISP-TS-COP-031`) and are cleared on session end and application restart (`WISP-TS-APP-003`).

### D6. Copilot adapter configuration

- `ClientMode::Empty`, stdio transport, bundled CLI (`bundled-cli` feature), extraction into `<WISP_DATA>/cache/copilot-cli/`, `COPILOT_CLI_PATH` honoured as administrator override.
- Child environment built from an explicit allowlist (PATH, HOME/USERPROFILE, TMP, locale, GitHub/Copilot-specific variables); everything else dropped — allowlist is configuration-driven (`WISP-TS-COP-003`, `WISP-TS-SEC-004`).
- Authentication: `use_logged_in_user = true` (existing Copilot CLI sign-in) as the R1 flow; `AuthenticationRequired` status with plain-language instructions when absent; token via OS credential store or env var for development. No embedded sign-in in R1.
- Streaming enabled; reasoning deltas discarded before they reach application state (`WISP-TS-COP-019`); final message reconciled against accumulated deltas by replacing, not appending.
- Session filesystem delegation routed through `WorkspaceGateway` with a path-keyed async write lock (`WISP-TS-COP-022..024`).
- Timeouts: client start 30 s, health ping 5 s, cancellation acknowledgement 5 s, shutdown 10 s — all configurable constants in one module.

### D7. Tool set separates proposal from mutation

Registered tools: `wisp_list_resources`, `wisp_read_resource`, `wisp_search_resources`, `wisp_propose_write`, `wisp_apply_approved_write`. Parameter schemas derive from typed Rust structs via the SDK `derive` feature (`WISP-TS-COP-026`). `wisp_propose_write` never mutates: it produces a file-change artefact with a diff; approval of that artefact authorises exactly one `wisp_apply_approved_write` for the approved content hash. Tool call IDs are tracked to guarantee at-most-once execution (`WISP-TS-TOOL-002`).

### D8. UI composition, theming, and rendering choices

- Layout via `TopBottomPanel::top` (header), left/right `SidePanel`, `CentralPanel` with scrollable history and bottom composer, per tech spec §17.3.
- All view logic lives in reducers and view-model builders that are unit-testable without a GPU; widgets stay thin.
- **Theming**: `theme.rs` defines `WispTheme { Light, Dark }` producing complete `egui::Style`/`Visuals`; widgets never hard-code colours. A header toggle switches theme in-frame; the choice persists in `settings.json`. Styling targets a Material-resembling look — minimalist, sharp, flat surfaces, restrained elevation/shadow, rounded corners — implemented with egui visuals only (no component library).
- **Markdown**: parse with `pulldown-cmark` and render through native egui widgets (headings, lists, emphasis, inline/fenced code with copy button, explicit-click links, basic tables). No HTML, no webview.
- **Diagrams/images**: raster via the `image` crate; SVG sanitised then rendered natively (allowlist of elements/attributes; scripts, external refs, and event handlers stripped — `WISP-TS-SEC-007`). Unrenderable diagrams fall back to source text.
- **Dialogs**: native folder selection via `rfd` (§29.8); file watching via `notify` for workspace refresh.

### D9. Operation state machine as the single concurrency gate

`OperationState` (tech spec §9.3) lives in `wisp-application`. R1 allows one active operation application-wide; the composer disables submission with an explanation while one is active (`WISP-FR-OP-007`). Terminal transitions are one-shot; late events after a terminal state are logged as diagnostics and otherwise ignored, which also implements cancellation semantics (`WISP-FR-OP-006`, `WISP-TS-COP-021`).

### D10. Requirement traceability

Every spec requirement in this change names the foundation IDs it covers. Tests reference the same IDs in their names or comments where practical. The tasks file maps phases to requirement groups, satisfying functional definition §26 ("an implementation-specific OpenSpec proposal MUST identify which requirements it delivers, defers, or cannot satisfy").

## Risks / Trade-offs

- [SDK surface may differ from the tech spec's citations (github-copilot-sdk 1.0.6 API details)] → Confine all SDK contact to `wisp-provider-copilot`; write adapter tests against mock JSON-RPC streams first; if an API mismatch appears, adjust only the adapter and record the deviation in the change.
- [egui 0.35 immediate-mode constraints (no retained rich-text editing, table ergonomics)] → Keep artefact rendering scoped to the R1 set; accept plain scrollable tables; move complexity into reducers where it is testable.
- [Symlink/junction edge cases differ per platform] → Dedicated path-policy test matrix including Windows drive/UNC paths; canonicalise-deepest-existing-ancestor strategy avoids TOCTOU on not-yet-created files; final revalidation at write time.
- [Streaming backpressure could stall the CLI or flood the UI] → Bounded channels plus delta coalescing; drop-to-diagnostics for events on terminated operations.
- [Single-change scope is large] → tasks.md is phased exactly along tech spec §28 (skeleton → local workbench → interaction core → Copilot adapter → tools → callbacks → hardening); each phase ends in a compiling, tested state so implementation can pause safely between phases.
- [Live Copilot behaviour untestable in CI] → Everything user-visible must pass against the mock provider (`WISP-TS-TEST-001`); live tests are opt-in behind explicit credentials.

## Migration Plan

Greenfield — nothing to migrate. Rollback is deleting generated code. Persistence schema starts at version 1 with mandatory version fields so later changes can migrate.

## Open Questions

None blocking. Two items intentionally deferred to implementation-time verification: exact `github-copilot-sdk` 1.0.6 API names (validated when the crate is first added) and macOS packaging polish (R1 acceptance targets Linux/Windows first, macOS ARM64 as the third target).
