## 1. Workspace Baseline and Dependency Boundaries

- [ ] 1.1 Create the Rust 2024 Cargo workspace, desktop app, and seven specified library crates under `wisp-grok`
- [ ] 1.2 Pin Rust 1.94+, `eframe`/`egui` 0.35.0, Copilot SDK 1.0.6 (derive + bundled-cli), Tokio 1.x, and reviewed secondary dependencies, then commit `Cargo.lock`
- [ ] 1.3 Encode the permitted crate dependency graph and add an automated Cargo-metadata boundary check for `WISP-TS-ARCH-001`–`006`, `011`
- [ ] 1.4 Add repository commands (or Makefile) for fmt, all-target/all-feature clippy with warnings denied, all-feature tests, release build, and combined validation
- [ ] 1.5 Establish fixture, conformance, integration, and target-specific test directories with a requirement-ID traceability manifest
- [ ] 1.6 Add stable application identity/configuration constants and keep every implementation/build output rooted in or derived from `wisp-grok`

## 2. Provider-Neutral Domain Model

- [ ] 2.1 Implement strongly typed IDs (WorkspaceId, SessionId, OperationId, etc.), workspace-relative `ResourcePath`, provider/model identity wrappers, capabilities, and opaque provider session references
- [ ] 2.2 Implement canonical session, message, context-reference, artefact, interaction, approval, tool-call, and activity records with schema-version fields
- [ ] 2.3 Implement the operation and tool state machines with one terminal transition, pending-request invalidation, and late-event rejection
- [ ] 2.4 Define provider-neutral `AgentProvider`, `AgentSession`, request, handle, sink, and normalized `AgentEvent` contracts in domain
- [ ] 2.5 Define typed `WispError` categories with safe summaries, next actions, redacted codes, and correlation fields
- [ ] 2.6 Add domain tests for state invariants, identity isolation, approval fingerprints, interaction validation, artefact validation, and error safety

## 3. Persistence, Sessions, and Settings

- [ ] 3.1 Resolve platform application data/cache/log directories and define versioned settings, app-state, session, activity, artefact, and provider record layouts
- [ ] 3.2 Implement atomic JSON replacement, serialized per-session writers, recoverable JSONL appends, stable-ID replay, and incomplete-tail reporting
- [ ] 3.3 Implement create/select/rename/confirm-delete/order session operations and canonical provider-independent history loading
- [ ] 3.4 Persist exact message context, artefacts, approval/tool outcomes, provider/model per operation, and token-free opaque continuation metadata
- [ ] 3.5 Implement last workspace/session restoration, recent-workspace bounds, preference persistence, and explicit local session/activity clearing
- [ ] 3.6 Implement schema migrations, unsupported-version errors, and isolation of a corrupt session from other sessions/workspaces
- [ ] 3.7 Add persistence tests for atomic failure, crash tails, idempotent replay, corrupt records, migrations, missing continuation, and no workspace metadata writes

## 4. Workspace and Resource Services

- [ ] 4.1 Implement native folder selection and exact active-workspace open, close, switch, recent, missing-restore, and refresh workflows
- [ ] 4.2 Implement normalized path parsing plus canonical containment checks for absolute, traversal, sibling-prefix, symlink, junction, drive, and UNC attacks
- [ ] 4.3 Implement the asynchronous `WorkspaceGateway` list/read/preview/write interfaces with bounded reads and cancellation
- [ ] 4.4 Implement lazy directory-first tree loading, stable sorting, configurable hidden patterns, case-insensitive name/path filtering, and debounced watcher invalidation
- [ ] 4.5 Implement safe bounded previews for UTF-8 text, Markdown/source/structured text, raster images, and metadata-only unsupported/binary/oversized fallbacks
- [ ] 4.6 Implement explicit file/directory-focus context selection, visible removal, submission snapshots, missing-resource state, and disclosure distinctions
- [ ] 4.7 Implement the platform `AtomicWriter` with same-directory temporary files, flush/sync, safe replace, and final boundary/target revalidation
- [ ] 4.8 Add workspace tests for every path attack, large trees, preview limits/encodings, external changes, stale targets, disk failure, and atomic replacement

## 5. Application Coordinator, Runtime, and Mock Provider

- [ ] 5.1 Implement bounded UI command and application event channels with the dedicated Tokio runtime and safe egui repaint signaling
- [ ] 5.2 Implement the application coordinator, command reducer, provider registry, service composition, and immutable UI view projections
- [ ] 5.3 Implement the one-active-operation guard with understandable second-send rejection and correct session/operation request ownership
- [ ] 5.4 Implement per-operation text-delta buffering/coalescing with reserved control-event delivery and final-message reconciliation
- [ ] 5.5 Implement local-first cancellation, bounded provider acknowledgement, tool/request invalidation, incomplete partial output, and late-event diagnostics
- [ ] 5.6 Implement the deterministic no-network mock provider scenarios for stream, delay, cancellation, failures, approvals, forms, tools, malformed/unsupported events, and late events
- [ ] 5.7 Add application tests for commands/events, saturation, concurrency, cancellation races, unavailable providers, persistence failures, and mock acceptance flows

## 6. Native Desktop Workbench

- [ ] 6.1 Implement the `eframe::App` shell with render-only UI state, event draining, command emission, and no blocking service calls
- [ ] 6.2 Implement the compact header with workspace/session/provider/model/status, workspace/session actions, panel toggles, settings, and direct theme switch
- [ ] 6.3 Implement Resources-left expanded, Activity-right collapsed, central chronological history, and bottom-fixed composer layout
- [ ] 6.4 Implement responsive collapse order and minimum-size behavior that preserves composer, pending actions, approvals, and toggles
- [ ] 6.5 Implement session selection/management dialogs and composer multiline input, resource chips, send/cancel states, and empty-message prevention
- [ ] 6.6 Implement centralized light/dark visuals with immediate runtime switching and persisted selection
- [ ] 6.7 Implement visible keyboard focus, shortcuts for core actions, labelled/icon statuses, unambiguous approval keys, and knowledge-worker terminology
- [ ] 6.8 Add UI reducer/view-model tests for defaults, resizing, composer availability, focus/actions, central requests, themes, and provider capability limitations

## 7. Artefacts and Structured Interactions

- [ ] 7.1 Implement stable validated `UiArtefact` variants, update semantics, payload limits, and safe invalid/unsupported fallback cards
- [ ] 7.2 Implement native Markdown rendering for required constructs, copyable code, explicit external links, and no HTML/webview execution
- [ ] 7.3 Implement updatable progress plus informational, warning, success, and error notification renderers
- [ ] 7.4 Implement wide-content table rendering and conventional copy/export output
- [ ] 7.5 Implement form and question models/renderers keyed by `InteractionId` with required-field display, supported controls, Submit, and Cancel
- [ ] 7.6 Implement safe raster image and limited sanitized diagram/SVG rendering or readable fallback after dependency review
- [ ] 7.7 Implement file-preview/proposed-write artefacts with target, immutable digest, base identity, and safe before/after diff where practical
- [ ] 7.8 Implement the Interaction Broker with schema pre-validation, submit revalidation, asynchronous correlation, history recording, cancellation, and unsupported-mode results
- [ ] 7.9 Add artefact/interaction tests for malformed payloads, update identity, active diagram content, form validation, stale requests, and safe fallbacks

## 8. Tool and Approval Brokers

- [ ] 8.1 Implement the Tool Broker registry, typed schema validation, lifecycle, operation cancellation, duplicate-call idempotency, and structured results
- [ ] 8.2 Implement controlled list, bounded text read, name/path search, propose-write, and apply-exact-approved-write tools
- [ ] 8.3 Enforce R1 tool policy for allowed reads, binary disclosure, proposed writes, required mutation approval, and absence of delete/move/process/network/outside tools
- [ ] 8.4 Implement immutable write proposals and fingerprints over operation, tool, target, content/arguments, base target, and policy version
- [ ] 8.5 Implement the Approval Broker with pending-only resolution, Reject, Allow once, narrow in-memory Allow for session, restart expiry, and supersession invalidation
- [ ] 8.6 Implement central approval cards showing plain action, target, provider, reason, exact scope choices, and resolved outcome
- [ ] 8.7 Integrate atomic execution with final path/target/fingerprint validation and persist consequential approval/write outcomes before full completion
- [ ] 8.8 Add adversarial tests for duplicate callbacks, changing content/target, post-approval symlink escape, stale/late decisions, restart expiry, denial, and disk failure

## 9. GitHub Copilot Adapter

- [ ] 9.1 Implement lazy SDK client ownership with `ClientMode::Empty`, bundled CLI stdio transport, WISP runtime/cache directories, exact version diagnostics, and explicit CLI override
- [ ] 9.2 Implement reviewed child-environment allowlisting that excludes unrelated provider/cloud secrets and add environment-isolation tests
- [ ] 9.3 Implement authentication status using existing CLI login first, approved secure sources second, development environment last, with no token serialization or display
- [ ] 9.4 Implement cancellable startup, health ping, model discovery/selection, explicit capability reporting, and bounded retry/timeout behavior
- [ ] 9.5 Implement session create/resume, WISP system instructions, exact model persistence, resume-failure recreation, and disclosed bounded context replay
- [ ] 9.6 Implement streaming event mapping, delta/final reconciliation, typed error mapping, unknown-event diagnostics, and complete reasoning-content suppression
- [ ] 9.7 Implement provider abort and disconnect semantics with pending handler invalidation and late-event suppression
- [ ] 9.8 Implement concurrency-safe SDK `SessionFsProvider` delegation through Workspace Gateway and identical explicit-tool write policy
- [ ] 9.9 Register only WISP typed tools and implement asynchronous permission, elicitation, user-input, and hook bridges to central brokers/activity
- [ ] 9.10 Explicitly disable Canvas, memory, infinite/remote sessions, ambient CLI mode, approve-all handling, and remote telemetry export in production tests/config
- [ ] 9.11 Add mocked protocol/SDK adapter tests for configuration, mapping, handlers, correlation, cancellation, redaction, resumption, unknown events, and session filesystem concurrency

## 10. Activity, Privacy, and Error Recovery

- [ ] 10.1 Implement normalized chronological Activity entries for provider, workspace, tool, approval, interaction, persistence, security, operation, and diagnostic categories
- [ ] 10.2 Correlate entries by session/operation/provider and distinguish explicit context, local reads, remote disclosure, security relevance, timing, and provider-reported usage
- [ ] 10.3 Implement structured `tracing`, safe CLI stdout/stderr capture, pre-sink secret/path/payload redaction, correlation fields, and bounded rolling retention
- [ ] 10.4 Ensure hidden reasoning and full file content never reach visible or durable observability sinks by default
- [ ] 10.5 Implement ordinary-language central errors and next actions for provider, workspace, tool, approval, persistence, configuration, and unsupported-capability failures
- [ ] 10.6 Implement graphical provider/privacy/credential status and remote-processing/data-category explanations without misleading upload or offline claims
- [ ] 10.7 Add recovery/redaction tests for embedded secrets, raw SDK errors, missing workspace, expired provider session, malformed callbacks, log rotation, and durable security events

## 11. End-to-End Conformance and Security Hardening

- [ ] 11.1 Automate functional AC-001 through AC-003 for workspace open/restore and exact resource-context submission
- [ ] 11.2 Automate functional AC-004 and AC-005 for bounded streaming, terminal state, cancellation, incomplete output, and late results
- [ ] 11.3 Automate functional AC-006 and AC-007 for exact write approval/rejection, no pre-approval mutation, denial, and Activity
- [ ] 11.4 Automate functional AC-008 through AC-010 for forms, provider unavailability, and unsupported preview recovery
- [ ] 11.5 Automate functional AC-011 and AC-012 for transparent redacted activity and provider-independent session persistence
- [ ] 11.6 Automate technical acceptance for crate boundaries, mock independence, Copilot startup/configuration, model discovery, streaming reconciliation, and reasoning suppression
- [ ] 11.7 Automate technical acceptance for path traversal/symlink rejection, stale approval invalidation, supported/unsupported input, and corrupt-session isolation
- [ ] 11.8 Run platform-focused threat tests for junction/symlink races, atomic replacement, environment leakage, arbitrary content execution, and external-link confirmation
- [ ] 11.9 Generate and review a traceability report covering every mandatory R1 item, foundation requirement group, technical acceptance criterion, and explicit deferral

## 12. Packaging and Release Readiness

- [ ] 12.1 Add application icons, desktop metadata, license/dependency notices, default non-secret configuration, and bundled-CLI cache/extraction diagnostics
- [ ] 12.2 Create Windows x86-64, Linux x86-64, and macOS ARM64 package workflows with no credentials or development fixtures
- [ ] 12.3 Verify the native window/local workbench starts before Copilot and remains usable through CLI extraction, authentication, health, or model-discovery failure
- [ ] 12.4 Implement and test ordered bounded shutdown: stop work, resolve/cancel, invalidate, flush state, disconnect sessions/client, flush logs, and close
- [ ] 12.5 Run fmt, clippy, offline tests, release build, dependency audit, OpenSpec validation, conformance traceability, and target package smoke tests
- [ ] 12.6 Run opt-in protected live Copilot tests for startup, authentication, models, session, streaming, cancellation, read tool, approval bridge, and disconnect
- [ ] 12.7 Confirm the final application identifier/organization, SVG strategy, credential-store scope, documented limitations, and R1 deferrals before release sign-off
