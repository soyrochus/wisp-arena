## ADDED Requirements

### Requirement: Frozen Rust baseline
The implementation SHALL use Rust edition 2024 with Rust 1.94 or later and exact principal pins for `eframe` 0.35.0, `egui` 0.35.0, and `github-copilot-sdk` 1.0.6 with `derive` and `bundled-cli`. `Cargo.lock` SHALL be committed. A principal upgrade SHALL require release-note, API/protocol, test, and packaging review.

#### Scenario: Resolve a clean build
- **WHEN** the repository is built from the committed manifest and lockfile
- **THEN** Cargo resolves the reviewed principal versions rather than an unbounded latest release

### Requirement: Compile-time crate boundaries
The Cargo workspace SHALL contain a desktop composition root and distinct domain, application, workspace, persistence, Copilot provider, mock provider, and egui UI crates with the permitted dependency direction. Domain SHALL depend on no WISP crate; only the Copilot adapter SHALL depend on its SDK; and only UI/composition SHALL depend on `egui`/`eframe` (`WISP-TS-ARCH-011`).

#### Scenario: Validate Cargo metadata
- **WHEN** automated boundary checks inspect workspace dependencies
- **THEN** every required crate follows the allowed graph and each prohibited provider/UI dependency fails validation

### Requirement: Standard repository validation
The repository SHALL provide commands that run formatting checks, clippy for all workspace targets/features with warnings denied, all-feature workspace tests, and a release build. The validation entrypoint SHALL fail if any component fails.

#### Scenario: Run full local validation
- **WHEN** a contributor invokes the documented combined validation workflow
- **THEN** it executes formatting, lint, tests, dependency checks, requirement traceability checks, and release compilation with a nonzero result on failure

### Requirement: Layered deterministic test coverage
Automated tests SHALL cover domain invariants, canonical workspace attacks, preview limits, atomic writes and stale targets, application commands/events, session and persistence recovery, approval/interaction lifecycle, event coalescing, cancellation, provider unavailability, adapter mapping/redaction, and UI reducer behavior. Core acceptance SHALL run against the mock provider without network or credentials (`WISP-TS-TEST-001`).

#### Scenario: Run tests offline
- **WHEN** the standard test suite runs without Copilot credentials or network
- **THEN** deterministic mock and fixture tests exercise every mandatory critical behavior and do not attempt live provider access

### Requirement: Opt-in live Copilot integration
Live tests SHALL be disabled by default and require explicit protected credentials. When enabled, they SHALL validate client health, authentication, model discovery, session creation, streaming, cancellation, controlled read, approval bridge, and clean disconnect without persisting secrets.

#### Scenario: Run default CI without credentials
- **WHEN** CI has no explicit live-test opt-in
- **THEN** live Copilot tests are skipped while adapter contract and synthetic protocol tests still run

### Requirement: Foundation requirement traceability
Conformance tests and implementation tasks SHALL retain applicable `WISP-FR-*`, `WISP-SEC-*`, `WISP-QA-*`, and `WISP-TS-*` identifiers. Every WISP R1 mandatory capability and AC-001 through AC-012 SHALL map to at least one automated or documented target-specific acceptance check.

#### Scenario: Audit R1 conformance
- **WHEN** the traceability report is generated
- **THEN** it identifies the implementation/test coverage for every mandatory R1 item, every critical acceptance scenario, and every technical acceptance criterion, with deferrals explicitly marked

### Requirement: Native target packages
Release automation SHALL build packages for Windows x86-64, Linux x86-64, and macOS ARM64 where dependencies support them. A package SHALL contain the WISP executable, icons and desktop metadata, license/dependency notices, default non-secret configuration, and SDK-managed Copilot CLI payload, but no credentials or development fixtures (`WISP-TS-PKG-*`).

#### Scenario: Inspect a release package
- **WHEN** a target package is assembled
- **THEN** it contains required runtime assets and notices, identifies the app consistently, and contains no user credential or test fixture

### Requirement: Provider-independent startup package behavior
The installed native window SHALL become usable before slow provider initialization completes. Local workspace browsing, prior history, settings, and the mock provider SHALL remain usable when Copilot extraction, authentication, health, or model discovery fails (`WISP-TS-PKG-001`).

#### Scenario: Bundled CLI extraction fails
- **WHEN** the managed Copilot CLI cannot be extracted from a release package
- **THEN** WISP explains the provider failure while the installed local workbench and mock provider remain usable

### Requirement: Ordered bounded shutdown validation
Packaging tests SHALL verify shutdown prevents new operations, confirms or cancels active work, invalidates pending requests, flushes WISP state, disconnects provider sessions/client, flushes logs, and closes within a bounded best-effort timeout.

#### Scenario: Package exits with active provider session
- **WHEN** the user closes a packaged application after resolving any active-operation confirmation
- **THEN** shutdown follows the required order and leaves recoverable canonical state without orphaned approved local execution

### Requirement: R1 scope guard
Release conformance SHALL fail if the product substitutes IDE, terminal, web, unrestricted automation, or provider-specific behavior for a mandatory WISP capability, or claims deferred features as delivered without an approved specification change.

#### Scenario: Audit deferred functionality
- **WHEN** release scope is reviewed
- **THEN** concurrent agents, arbitrary commands, remote workspaces, plug-ins, office editing, provider memory/infinite sessions, and other deferred features are explicitly absent or separately specified

