# Tasks — Bootstrap WISP R1

Phased along tech spec §28. Each phase ends in a compiling, tested state (`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, release build).

## 1. Skeleton and boundaries (Phase 1)

- [ ] 1.1 Create the Cargo workspace: `apps/wisp-desktop`, `crates/wisp-domain`, `wisp-application`, `wisp-workspace`, `wisp-persistence`, `wisp-provider-copilot`, `wisp-provider-mock`, `wisp-ui-egui`; pin Rust 1.94 / edition 2024, eframe/egui `=0.35.0`, `github-copilot-sdk =1.0.6` (`derive`, `bundled-cli`), Tokio 1.x; commit `Cargo.lock` and `rust-toolchain.toml`
- [ ] 1.2 Implement `wisp-domain`: typed IDs, `ProviderIdentity`/`ProviderCapabilities`, `OperationState`, `AgentEvent`, `InteractionRequest`, `ApprovalRequest`/`ApprovalDecision`/fingerprint type, `ActivityEntry`, artefact model, `WispError`/`WispErrorKind` — with unit tests for state-machine and terminal-transition invariants
- [ ] 1.3 Define `AppCommand`/`AppEvent` enums and the `AgentProvider`/`AgentSession` traits in `wisp-application`
- [ ] 1.4 Create the minimal eframe shell in `wisp-ui-egui` + `wisp-desktop`: window, empty three-region layout, Tokio runtime started in the composition root, bounded command/event channels, repaint handle
- [ ] 1.5 Implement the mock provider skeleton (streamed answer scenario) against the provider contract
- [ ] 1.6 Add a dependency-boundary guard test (only `wisp-provider-copilot` → SDK; only UI crates → egui) and the validation command script

## 2. Local workbench (Phase 2)

- [ ] 2.1 Implement `wisp-workspace` path policy: the eight-step canonical boundary validation with the full test matrix (absolute, traversal, sibling-prefix, symlink escape, Windows drive/UNC)
- [ ] 2.2 Implement `WorkspaceGateway`: lazy directory listing, bounded read with binary/size detection, preview (text, Markdown, JSON/YAML/TOML/XML, raster images, metadata fallback), atomic write with pre-mutation revalidation
- [ ] 2.3 Implement workspace selection (rfd native dialog), recent workspaces, switching/closing rules, refresh + `notify` watcher
- [ ] 2.4 Implement `wisp-persistence`: platform data directory, `settings.json`/app-state atomic replace, per-session `session.json` + `messages.jsonl` + `activity.jsonl` append/recovery, schema versions, corruption isolation tests
- [ ] 2.5 Implement session service: create/select/rename/delete (with confirmation), recent-activity ordering, restore last workspace+session on startup, missing-workspace recovery flow
- [ ] 2.6 Build the three-region UI: header (workspace/session/provider/model/status, session controls, panel toggles, settings), resource tree with filter, preview pane, central history, composer with context chips, Activity panel; responsive collapse rules
- [ ] 2.7 Implement theming in `theme.rs`: light + dark `egui::Visuals`/`Style` with Material-resembling styling, header toggle with in-frame switch, persisted selection; readability check in both themes
- [ ] 2.8 Implement the activity journal service and Activity panel rendering (ordered, categorised, expandable, security-relevant marking, redaction layer)

## 3. Interaction core (Phase 3)

- [ ] 3.1 Implement the application coordinator: command handling, operation state machine, single-active-operation gate with user-visible explanation, event fan-out with delta coalescing
- [ ] 3.2 Implement streaming message display: in-progress vs completed styling, partial-output-on-cancel marking, composer submit rules (Enter/Shift+Enter, empty-message block)
- [ ] 3.3 Implement the artefact registry and renderers: Markdown (pulldown-cmark → native widgets, copyable code blocks, explicit-click links), progress (in-place updates), notifications, tables, file preview/diff artefact, unsupported-artefact fallback
- [ ] 3.4 Implement forms: field set, required/optional, validation at render/submit/broker, submit+cancel, readable session record, structured response by `InteractionId`
- [ ] 3.5 Implement the Interaction Broker (correlated async responses, invalidation on operation termination) and the Approval Broker (fingerprint construction per design D5, allow-once/allow-session/reject, pending-only acceptance, restart invalidation, audit entries)
- [ ] 3.6 Implement cancellation flow end-to-end with the mock provider: Cancelling state, invalidation, bounded timeout, late-event discard
- [ ] 3.7 Extend the mock provider to all deterministic scenarios (delayed answer, error, approval, form, tool request, unsupported artefact, malformed event, late event) and write application acceptance tests for AC-003/004/005/007/008 against it

## 4. Copilot adapter (Phase 4)

- [ ] 4.1 Implement client runtime: `ClientMode::Empty`, stdio transport, bundled CLI extraction to cache, `COPILOT_CLI_PATH` override, environment allowlist, startup timeout + health ping, SDK/CLI versions in diagnostics
- [ ] 4.2 Implement authentication status handling (`use_logged_in_user`, token fallback, `AuthenticationRequired` state with plain-language UI guidance, no restart loop)
- [ ] 4.3 Implement model discovery and selection persistence, including vanished-model fallback
- [ ] 4.4 Implement session runtime: `SessionConfig` per spec (memory/infinite/Canvas disabled), create/resume with `ProviderSessionRef`, resume-failure fallback, canonical system instruction kept in WISP config with tests
- [ ] 4.5 Implement event mapper: delta correlation, final-message reconciliation, reasoning-event suppression, unknown-event redaction, error mapping with redaction — tested against mock JSON-RPC streams without a live account
- [ ] 4.6 Implement cancellation via `session.abort()` with bounded acknowledgement timeout

## 5. Controlled tools (Phase 5)

- [ ] 5.1 Implement the Tool Broker: registration, typed schema validation, tool-call state machine, at-most-once execution per provider call ID, structured errors, activity entries
- [ ] 5.2 Implement `wisp_list_resources`, `wisp_read_resource`, `wisp_search_resources` with the R1 default policy (allow within workspace)
- [ ] 5.3 Implement `wisp_propose_write` → file-change artefact with diff (no mutation) and `wisp_apply_approved_write` → approval-gated atomic write applying exactly the approved content hash
- [ ] 5.4 Implement the `SessionFsProvider` bridging to `WorkspaceGateway` with path-keyed write serialisation; delegated writes pass the same approval policy
- [ ] 5.5 Security tests: WISP-TS-AC-WS-001/002, approval-fingerprint change (WISP-TS-AC-APP-002), symlink-introduced-after-approval, stale approval rejection

## 6. Structured callbacks (Phase 6)

- [ ] 6.1 Implement `PermissionHandler` bridging to the Approval Broker (async wait, stable IDs, cancellation → rejection)
- [ ] 6.2 Implement `ElicitationHandler`: schema validation (object root, supported field types), mapping to form interactions, unsupported-schema safe result, no auto-opening URLs
- [ ] 6.3 Implement `UserInputHandler`: question interaction with choices/freeform, session/operation correlation, inactive-operation rejection
- [ ] 6.4 Implement session hooks → normalised activity records (lifecycle, prompt, tool, approval, error, disconnect)
- [ ] 6.5 Adapter test suite per tech spec §24.4: Empty-mode assertion, session config, event mapping, reasoning suppression, handler correlation, cancellation, resume fallback, unknown events, redaction

## 7. Hardening, acceptance, and packaging (Phase 7)

- [ ] 7.1 Implement orderly shutdown (block new ops, confirm/cancel active op, invalidate, flush, disconnect, stop client, flush logs, forced timeout) and close-during-operation confirmation
- [ ] 7.2 Implement keyboard accessibility: core actions reachable, visible focus, no ambiguous default approval key, label/icon (not colour-only) status
- [ ] 7.3 Corruption recovery passes: damaged session isolation, torn JSONL trailing record, newer-schema compatibility error
- [ ] 7.4 Structured `tracing` setup: rolling files, bounded retention, correlation IDs, redaction layer, provider stdout/stderr capture; telemetry export off by default
- [ ] 7.5 Full acceptance run against the mock provider covering AC-001..AC-012 and the UI tests of tech spec §24.6
- [ ] 7.6 Opt-in live Copilot integration tests (startup, auth, models, session, streaming, cancel, read tool, approval bridge, disconnect), skipped by default in CI
- [ ] 7.7 Packaging: release builds for Windows x86-64, Linux x86-64, macOS ARM64; app ID, icons, licences, bundled CLI payload; window-before-provider startup verified
- [ ] 7.8 Traceability review: map delivered/deferred requirement IDs (functional §26, tech spec §31) and confirm no prohibited shortcut (§30) is present
