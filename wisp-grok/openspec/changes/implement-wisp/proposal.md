## Why

WISP has a complete functional definition and technical specification in the shared foundation documents, but wisp-grok starts with an empty implementation and OpenSpec tree. This change turns those two authoritative documents into a traceable set of capability specifications and an implementation plan so that the Grok agent can build a correct, self-contained WISP R1 native desktop application inside the wisp-grok directory.

## What Changes

- Create the full WISP R1 Rust Cargo workspace under wisp-grok following the mandated crate boundaries (wisp-domain, wisp-application, wisp-workspace, wisp-persistence, wisp-provider-copilot, wisp-provider-mock, wisp-ui-egui, apps/wisp-desktop).
- Implement every R1-mandatory capability from the functional definition §24.1: native egui/eframe desktop shell with compact header and three-region layout, local workspace selection and safe browsing, resource preview and context selection, persistent WISP-owned sessions, streaming agent operations with one-active limit and cancellation, structured artefacts, controlled read/list/propose-write/apply tools, explicit approvals, activity observability, and out-of-workspace local persistence.
- Integrate a deterministic mock provider (always available, no network) and a properly confined GitHub Copilot adapter using the official SDK at the validated baseline (ClientMode::Empty).
- Enforce the technical architecture: provider-neutral domain contracts, strict dependency direction, async command/event boundary with bounded channels, workspace path policy after symlink canonicalisation, approval fingerprinting and invalidation, reasoning suppression, atomic persistence with corruption isolation.
- Add native light/dark themes togglable from the header, responsive layout behaviour, safe artefact renderers, and the complete validation command suite.
- Explicitly defer everything listed in functional definition §24.3 (multiple concurrent operations, arbitrary commands, remote workspaces, plug-ins, office document editing, etc.).

## Capabilities

### New Capabilities

- `desktop-workbench`: Native `egui`/`eframe` application shell, compact header exposing workspace/session/provider/model/status/actions, three-region layout (Resources left expanded, central interaction, Activity right collapsed), responsive resizing, light/dark/system appearance with immediate header toggle (`WISP-FR-UI-001`–`012`, `WISP-QA-UI-*`).
- `workspace-resources`: Workspace selection via native dialog, boundary definition, non-pollution of user directories, lazy hierarchical resource browsing, name/path filtering, text/Markdown/image preview, explicit resource selection for message context (`WISP-FR-WS-*`, `WISP-FR-UI-002` etc.).
- `sessions-persistence`: WISP-owned persistent sessions (create/rename/delete/select/restore), canonical history independent of provider, last-workspace/session restoration, preference storage, atomic and append-only storage formats with schema versions and corruption tolerance outside any selected workspace (`WISP-FR-APP-*`, `WISP-FR-PERS-*`).
- `provider-runtime`: Provider-neutral contracts (`AgentProvider`, events, capabilities), registry, fully deterministic mock provider usable without credentials, GitHub Copilot adapter confined to `wisp-provider-copilot` using SDK 1.0.6 + bundled-cli at `ClientMode::Empty`, model discovery, streaming mapping, and error redaction (`WISP-TS-PROV-*`, `WISP-TS-COP-*`).
- `agent-operations`: Message submission with context, operation state machine, one active operation at a time, incremental streaming of formatted text, cancellation, late-event handling, typed user-facing errors, and clean shutdown (`WISP-FR-OPS-*`, `WISP-TS-APP-*`).
- `structured-artefacts`: Native, validated rendering of Markdown, progress, notifications, tables, forms (with validation), diagrams, file proposals/diffs, approvals, and safe fallback for unsupported artefact types; no provider-generated executable UI (`WISP-FR-ART-*`, `WISP-TS-UI-*`).
- `controlled-tools`: Tool Broker, typed R1 tools (`wisp_list_resources`, `wisp_read_resource`, `wisp_search_resources`, `wisp_propose_write`, `wisp_apply_approved_write`), workspace-gateway enforcement, path policy, immutable proposals, atomic writes, no delete/move/shell/network in R1 (`WISP-FR-TOOL-*`, `WISP-TS-TOOL-*`, `WISP-TS-WS-*`).
- `approvals-interactions`: Approval Broker and interaction handling for structured elicitation, exact-action fingerprinting, allow-once/allow-for-session/reject scopes, central-surface presentation of actionable requests, invalidation on change/cancel, and correlation to originating operation (`WISP-FR-APPROVAL-*`, `WISP-TS-APP-*`).
- `activity-observability`: Chronological, user-inspectable activity journal with categorised, redacted entries for provider state, resource access, tool invocations, approvals, errors, and timing; no hidden reasoning or full secret disclosure (`WISP-FR-ACT-*`, `WISP-TS-OBS-*`).
- `settings-security`: Ordinary-user settings UI, provider/model selection and capability display, secure credential sourcing (never persisted in WISP files), remote-processing disclosure, theme controls, privacy and data handling disclosures (`WISP-FR-SET-*`, `WISP-SEC-*`, `WISP-TS-PERS-*`).
- `packaging-validation`: Enforced Cargo workspace and crate dependency boundaries, frozen baseline dependencies with committed lockfile, automated conformance and security tests, traceability to requirement IDs, release packaging for Linux/macOS/Windows, and full validation command (`WISP-TS-ARCH-*`, `WISP-TS-TEST-*`, `WISP-TS-PKG-*`).

### Modified Capabilities

None. The OpenSpec repository in wisp-grok contains no prior capability specifications.

## Impact

- Introduces the complete self-contained Rust implementation under wisp-grok only: the seven required crates plus desktop app, test structure, and fixtures. Nothing is added to or modified in foundation/, sibling wisp-* directories, or outside wisp-grok.
- Pins and commits the validated technical baseline: Rust 2024 edition / 1.94+, eframe/egui =0.35.0, github-copilot-sdk =1.0.6 (derive, bundled-cli), Tokio 1.x, and the recommended supporting crates. Cargo.lock is committed.
- Adds WISP-owned application data (settings, sessions, activity, logs) using platform directories while guaranteeing the user-selected workspace remains untouched except for explicitly approved writes.
- Brings in the GitHub Copilot remote service (via SDK-managed CLI) for the real provider while keeping the entire application usable offline with the mock.
- Establishes all security, approval integrity, redaction, and boundary contracts required by both foundation documents.
- Delivers 100% of the R1 mandatory capabilities, all critical acceptance scenarios, and the technical acceptance criteria for the GitHub Copilot implementation profile.
