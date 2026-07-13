## Context

`wisp-codex` currently contains an empty OpenSpec repository and no implementation. The authoritative inputs are `foundation/wisp-functional-definition.md` version 0.1.0 and `foundation/wisp-technical-specification.md` version 0.1.0. They define WISP R1 as a native desktop workbench for non-technical knowledge workers, with one user-selected local workspace, WISP-owned persistent sessions, a provider-neutral interaction model, GitHub Copilot as the first real provider, a mock provider, controlled local tools, explicit approval of mutations, safe structured artefacts, and inspectable activity.

The implementation has three important trust boundaries: the selected workspace is user-owned and must not be polluted; provider output, callbacks, paths, schemas, URLs, and tool arguments are untrusted; and the remote Copilot runtime must remain an adapter implementation detail. The UI thread must remain responsive while filesystem, persistence, provider, and tool work runs asynchronously. WISP history must remain readable even when Copilot, its CLI, credentials, or provider continuation state are unavailable.

The validated baseline is Rust 1.94 or later, Rust edition 2024, `egui`/`eframe` 0.35.0, GitHub Copilot SDK for Rust 1.0.6 with `derive` and `bundled-cli`, and Tokio 1.x. Principal versions are exact-pinned and `Cargo.lock` is committed. Requirement identifiers from both foundation documents are retained in code-level tests and conformance fixtures.

## Goals / Non-Goals

**Goals:**

- Deliver every mandatory WISP R1 capability and all functional and technical critical acceptance scenarios.
- Enforce compile-time separation among domain, application, workspace, persistence, UI, and provider-specific concerns.
- Keep all provider-originated local access behind WISP validation, policy, approval, and activity recording.
- Provide a responsive native desktop UI whose ordinary language and controls do not assume software-development expertise.
- Preserve canonical WISP history and preferences outside selected workspaces with atomic, versioned, corruption-tolerant storage.
- Make provider failure, cancellation, stale callbacks, unsupported capabilities, and damaged local state recoverable and testable.
- Produce deterministic tests with the mock provider and opt-in live Copilot verification.

**Non-Goals:**

- An IDE, text editor replacement, terminal, Git client, workflow engine, collaboration server, web client, or local HTTP service.
- Unrestricted commands, browser automation, remote workspaces, arbitrary network tools, or access outside the active workspace.
- Dynamic renderer plug-ins, provider-supplied executable UI, Copilot Canvas as the artefact protocol, or hidden-reasoning display.
- Concurrent active operations, multiple providers in one operation, autonomous background operation, or multiple windows in R1.
- Native editing or pixel-perfect rendering of PDF, DOCX, XLSX, or PPTX resources.
- Copilot memory, infinite sessions, remote sessions, or persisted workspace-wide approval policies.

## Decisions

### 1. Use a dependency-enforced Cargo workspace

The workspace contains `apps/wisp-desktop` plus `wisp-domain`, `wisp-application`, `wisp-workspace`, `wisp-persistence`, `wisp-provider-copilot`, `wisp-provider-mock`, and `wisp-ui-egui` crates. `wisp-domain` has no WISP-crate dependency; application, workspace, persistence, and provider adapters depend on domain; the UI depends only on application/domain contracts; and the desktop crate is the composition root. Only the Copilot adapter depends on `github-copilot-sdk`, and only the UI and desktop root depend on `egui`/`eframe` (`WISP-TS-ARCH-001`–`006`, `011`).

This is chosen over a single crate because dependency rules are security and maintainability controls, not merely folder organization. A single-crate spike would be faster initially but would make SDK/UI leakage hard to prevent.

### 2. Model identity, operations, events, and errors in a provider-neutral domain

Strongly typed UUID newtypes identify workspaces, sessions, operations, messages, tool calls, approvals, interactions, and artefacts. Provider and model IDs use explicit string wrappers; opaque provider session IDs exist only inside `ProviderSessionRef`. A single validated operation state machine permits exactly one terminal transition and invalidates pending approvals/interactions on termination. `AgentEvent`, `UiArtefact`, `ActivityEntry`, and `WispError` are WISP types; raw SDK values are translated and redacted in the adapter (`WISP-TS-PROV-001`–`003`).

This is chosen over passing SDK events through the application because provider vocabulary would otherwise become persistent product state and UI protocol.

### 3. Separate UI commands from asynchronous application events

The `eframe` thread sends `AppCommand` values through a bounded cross-thread channel of 256 commands. A dedicated Tokio multi-thread runtime owned by the desktop composition root processes commands and sends `AppEvent` values through a bounded channel of 1,024 events. The UI drains and reduces events at the start of each frame, then renders immutable projections and local widget state. Runtime producers call a thread-safe repaint handle after publishing events (`WISP-TS-ARCH-003`, `012`–`014`).

Text deltas are accumulated per operation and published at most once every 16 ms or when 4 KiB is buffered; status, terminal, approval, interaction, and error events are never coalesced. When the event channel is saturated, adjacent deltas for the same operation merge in a bounded accumulator; control events apply backpressure. This is chosen over unbounded channels, which could let a fast provider exhaust memory, and over direct callbacks, which would couple SDK locks and UI rendering.

### 4. Restrict R1 to one active operation application-wide

The application coordinator owns the concurrency guard. Submission while another operation is active is rejected with an understandable state, not queued invisibly. Cancellation first establishes the local `Cancelling` state, invalidates pending responses, stops future local tools, asks the adapter to abort, and reaches local `Cancelled` within five seconds even without provider acknowledgement. Late provider and tool events are ignored for state changes and retained only as redacted diagnostics (`WISP-FR-OP-*`, `WISP-TS-COP-020`–`021`).

Application-wide serialization is chosen over per-session concurrency because it is explicitly permitted for R1 and materially simplifies approval correlation and shutdown safety.

### 5. Centralize workspace access behind canonical path policy

Every resource operation uses `WorkspaceGateway` and a normalized, workspace-relative `ResourcePath`. Validation rejects absolute paths, prefixes, traversal, malformed components, and symlink/junction escapes; canonical containment is checked after resolution and repeated immediately before mutation. Reads have size/type limits, resource trees load lazily, and watchers trigger debounced refreshes. Opening or browsing never writes metadata to the workspace (`WISP-TS-WS-001`–`003`).

`rfd` provides native directory selection. `notify` supplies best-effort external-change signals, with explicit refresh as the reliable fallback. String-prefix checking was rejected because sibling-prefix and link escapes bypass it.

### 6. Make proposed writes immutable and apply them atomically

`wisp_propose_write` creates a file-change artefact containing workspace-relative target, proposed bytes/content, base metadata/hash when available, and a proposal digest; it performs no mutation. Approval fingerprints bind operation, tool, target, proposal digest, and policy version. Execution revalidates the workspace boundary and current target. A changed target or proposal invalidates approval. Application uses a same-directory temporary file, flush/sync as supported, atomic replace/rename, and directory sync where supported; platform-specific replacement is isolated behind an `AtomicWriter` trait (`WISP-TS-SEC-008`, `WISP-TS-APP-002`).

Direct write tools and in-place truncation were rejected because they weaken preview, stale-target detection, and crash recovery.

### 7. Store canonical state in versioned application-data files

The `directories` crate resolves a stable application identifier and platform data/cache/log locations. Settings and app state use atomic JSON replacement. Each session has versioned `session.json`, append-only `messages.jsonl` and `activity.jsonl`, an artefact directory, and token-free `provider.json`. Writers serialize mutations per session; recovery ignores and reports only an incomplete trailing JSONL record. Large binary artefacts are referenced by stable ID. Migration functions are explicit by schema version, and one corrupt session is quarantined logically without blocking other sessions (`WISP-TS-PERS-001`–`002`).

JSON/JSONL is chosen over an embedded database for R1 because records are naturally append-oriented, inspectable, and small; a database would improve complex querying but adds migration and recovery surface not needed by the product.

### 8. Keep GitHub Copilot in a confined adapter

The adapter exact-pins SDK 1.0.6, uses the SDK-managed bundled CLI over standard I/O, selects `ClientMode::Empty`, disables remote sessions, memory, infinite sessions, Canvas, and remote telemetry export, and records redacted SDK/CLI diagnostics. The CLI working directory and extraction cache are WISP application directories. The child environment is an allowlist containing only platform/runtime essentials and explicitly selected GitHub authentication variables; unrelated model/provider/cloud secrets are removed (`WISP-TS-COP-001`–`008`, `037`–`038`).

Startup is lazy, cancellable, and bounded to 15 seconds; health pings use 5 seconds; model discovery uses 10 seconds; disconnect and client shutdown each get 5 seconds within a 15-second total shutdown budget. Authentication prefers existing CLI login, then OS credential storage/managed credentials, then development environment variables. No embedded token field is added in R1.

This is chosen over `ClientMode::CopilotCli`, ambient PATH discovery, or full environment inheritance because those grant and disclose capabilities WISP has not approved.

### 9. Use runtime model discovery and bounded session recreation

The adapter discovers models from the provider and persists the exact model ID used per operation. Unavailable saved models require explicit defaulting or selection. Resume failure preserves WISP history and creates a new Copilot session. Recreation supplies WISP system instructions, the current user request and explicit selected-resource context, plus a bounded summary of prior visible WISP history: at most the most recent 20 message/artefact entries and 32 KiB total, truncated oldest-first with a visible activity entry. Full history is never silently resent (`WISP-TS-COP-011`–`015`).

A fixed bounded strategy is chosen over automatic full replay to prevent surprising disclosure and unbounded context use. Future token-aware summarization can replace it through an explicit change.

### 10. Delegate provider filesystem and tool requests to WISP brokers

Copilot `SessionFsProvider`, typed SDK tools, permission handlers, elicitation handlers, input handlers, and hooks only translate/correlate requests. The Tool Broker owns validation, idempotency, policy, execution, and activity. Initial exposed operations are list, text read, name/path search, propose write, and apply exact approved write. Binary disclosure requires explicit context or approval; delete, move, process, generic network, and outside-workspace tools are absent (`WISP-TS-COP-022`–`036`, `WISP-TS-TOOL-001`–`002`).

Provider-managed direct filesystem access and `ApproveAllHandler` were rejected because enforcement must remain WISP-owned and testable.

### 11. Correlate approvals and interactions through asynchronous brokers

Approval and interaction requests carry stable WISP IDs plus session, operation, provider, and original request IDs. Handlers await broker-owned one-shot responses without blocking OS or UI threads. Approvals support reject, allow once, and narrowly keyed allow-for-session; session grants remain in memory and expire at restart. Changed, stale, cancelled, terminated, or already-resolved requests reject safely. Forms accept a validated R1 JSON Schema subset (object root; string, boolean, integer, number, and single-choice enum fields) and validate again on submit. Unsupported schemas/modes return an explicit unsupported/cancelled result (`WISP-TS-APP-001`–`003`, `WISP-TS-COP-028`–`035`).

The brokers are chosen over adapter-owned dialogs because requests must remain visible in central history, durable in WISP state, and consistent across future providers.

### 12. Render only compiled, validated native artefacts

`wisp-ui-egui` uses a compiled renderer registry keyed by WISP artefact kind. Markdown is parsed with `pulldown-cmark` into native widgets; common raster images use `image`; SVG support is limited to a sanitizer plus a selected native rasterizer, with the exact secondary crate selected during dependency bootstrap after license/platform validation. No HTML, webview, JavaScript, Mermaid plug-in, SDK Canvas, or provider native code is executed. Unknown or invalid artefacts render a safe textual diagnostic card. Form widget state is keyed by `InteractionId`; links require explicit user action (`WISP-FR-ART-*`, `WISP-TS-UI-001`–`005`).

Native rendering is chosen over a webview to preserve the native-only architecture and eliminate a second executable UI trust domain.

### 13. Build the desktop layout and accessibility into state reducers

The header exposes workspace, session, provider/model, provider/operation status, session/workspace controls, panel toggles, settings, and an immediate light/dark switch. Resources start expanded, Activity starts collapsed, and central history/composer receive remaining space. Narrow layouts collapse Activity first and retain composer, pending interactions, approvals, and toggles. Theme values live centrally; focus, labels/icons, and keyboard commands are explicit. Approval cannot be granted through an ambiguous default key (`WISP-FR-UI-*`, `WISP-QA-ACC-*`).

Reducer/view-model tests are chosen as the primary UI logic tests because immediate-mode screenshot tests alone are fragile and do not prove behavior.

### 14. Separate durable activity from bounded diagnostic logging

Every meaningful provider, workspace, tool, approval, interaction, persistence, security, and operation event becomes a normalized chronological `ActivityEntry` with correlation IDs. Security-relevant approval/write outcomes persist with sessions. `tracing` writes redacted rolling diagnostic logs capped at seven files of 10 MiB each; raw secrets, authorization headers, full file bodies, and reasoning events are dropped before sinks. Provider reasoning content is neither rendered nor persisted; its presence may only produce a generic `Working` status (`WISP-TS-OBS-001`–`003`, `WISP-TS-COP-019`).

Normalized activity is chosen over displaying raw provider logs because ordinary users need stable product terms and raw payloads may contain secrets or provider internals.

### 15. Validate through deterministic layers and opt-in live tests

Domain, workspace, application, adapter, persistence, and UI-reducer tests mirror the foundation test matrix. The mock provider deterministically covers streaming, delay, cancellation, provider failure, approval, form, tool, unsupported/malformed artefact/event, and late-event scenarios without credentials. Copilot adapter tests use mocked protocol/events and in-memory session filesystem support. Live Copilot tests are ignored/skipped by default and require explicit protected credentials. CI runs formatting, clippy with warnings denied, all-feature workspace tests, release build, dependency-boundary inspection, and OpenSpec/requirement traceability checks.

This is chosen over live-only integration coverage because authentication and network variability would make core acceptance nondeterministic.

### 16. Package a native application with provider startup decoupled from window startup

The initial release targets Windows x86-64, Linux x86-64, and macOS ARM64. Packages contain the WISP executable, icons/desktop metadata, notices, default non-secret configuration, and SDK-managed bundled Copilot CLI payload. The native window and local/mocked functions appear before Copilot startup completes. Shutdown prevents new work, resolves/cancels the active operation, invalidates callbacks, flushes canonical state, disconnects sessions/client, flushes logs, and exits after the bounded best-effort timeout (`WISP-TS-PKG-001`).

Bundling is chosen over requiring an arbitrary system Copilot executable because it gives a validated, diagnosable provider baseline.

## Risks / Trade-offs

- [Exact 2026 dependency APIs may differ from the draft examples] → Pin the validated principal versions, isolate secondary libraries behind small adapters, compile phase-by-phase, and require an explicit baseline-change proposal for upgrades.
- [Cross-platform canonicalization and atomic replacement differ, especially for Windows junctions and locked files] → Put them behind platform-tested traits, add adversarial fixtures per target, and fail closed when containment or replacement cannot be proven.
- [A bounded channel can delay control events during extreme streams] → Reserve control-event capacity, coalesce only text deltas, instrument saturation, and test cancellation/approval under load.
- [JSONL persistence can duplicate or lose a final record around crashes] → Assign stable IDs, serialize writers, flush consequential outcomes, tolerate only an incomplete trailing record, and make replay idempotent.
- [Allow-for-session can be misunderstood as broad permission] → Key grants to action class and constrained target policy, show the scope in plain language, never persist R1 grants, and re-fingerprint every mutation.
- [Copilot CLI or SDK behavior may expose an unexpected capability] → Use `ClientMode::Empty`, explicit registration, minimized environment, adapter contract tests, unknown-event diagnostics, and fail-closed mapping.
- [Native Markdown/SVG rendering is less feature-rich than browser rendering] → Support the safe R1 subset, preserve readable source/fallbacks, and defer richer formats rather than introducing executable web content.
- [History recreation may omit context the user expects] → Show when a new provider session is created, record what bounded history/context categories were supplied, and keep full WISP history locally visible.
- [Single-operation concurrency limits advanced workflows] → Explain the limit in the composer; preserve operation/session ownership so later concurrency can be introduced by a dedicated change.
- [Bundled CLI increases package size and platform build complexity] → Cache/extract through the SDK, expose versions and failures diagnostically, and validate packages on each target.

## Migration Plan

1. Create the pinned Cargo workspace, crate boundaries, validation commands, and versioned domain contracts with no user data format yet.
2. Implement the native shell, mock provider, application coordinator, workspace gateway, persistence, sessions, and activity; validate local-only acceptance scenarios.
3. Add operation streaming, artefacts, interactions, approvals, and controlled tools against deterministic mock scenarios.
4. Add the confined Copilot adapter, model/authentication lifecycle, session filesystem delegation, handlers, and redaction; keep live tests opt-in.
5. Harden path, persistence, cancellation, corruption, stale-action, and shutdown behavior; then build and smoke-test native packages.
6. Mark the data schema as R1 only after migration/recovery fixtures pass. Pre-release data may be cleared through an explicit development command; released data is upgraded only by versioned migrations and never silently discarded.

Rollback before the first release is removal of the generated application tree while retaining OpenSpec artifacts. After release, binaries may roll back only when their supported schema range includes the stored version; otherwise the application opens read-only recovery/export guidance rather than downgrading or deleting state.

## Open Questions

- Select the native SVG sanitizer/rasterizer after confirming Rust 1.94 compatibility, license, and all three packaging targets; if none satisfies the controls, R1 uses raster diagrams plus readable SVG source fallback.
- Confirm the final reverse-DNS application identifier and organization display name before release packaging; development builds use `com.wisp.wisp` without treating it as final branding.
- Confirm whether enterprise deployments require an OS credential-store integration in R1. Existing Copilot CLI login remains the ordinary-user baseline and no credential is stored in WISP JSON either way.
