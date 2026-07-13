## ADDED Requirements

### Requirement: Cargo workspace boundaries
The implementation SHALL be a single Cargo workspace whose members and dependency graph exactly match the mandated structure. Only `wisp-provider-copilot` may depend on the Copilot SDK; only UI/desktop crates may depend on egui/eframe (`WISP-TS-ARCH-001`–`006`).

#### Scenario: Enforce boundaries at build time
- **WHEN** dependency metadata is inspected (or the boundary check script runs)
- **THEN** violations of the allowed dependency graph are reported as errors

### Requirement: Frozen baseline and committed lockfile
Principal dependencies SHALL be exact-pinned to the versions stated in the technical specification. `Cargo.lock` SHALL be committed and treated as part of the reproducible build input (`WISP-TS-PKG-002`).

#### Scenario: Reproducible build
- **WHEN** the workspace is built from a clean checkout
- **THEN** the same crate graph and versions are used as in the reference environment

### Requirement: Mandatory validation command
From the project root, the following command SHALL succeed:
`cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace --all-features && cargo build --workspace --release`
Live provider tests SHALL be opt-in (`WISP-TS-TEST-001`–`003`).

#### Scenario: Run full validation
- **WHEN** the validation command is executed in CI or locally
- **THEN** formatting, lint, tests (mock), and release build all pass

### Requirement: Requirement traceability
Tests, conformance fixtures, and code comments SHALL retain references to the originating `WISP-FR-*`, `WISP-TS-*`, `WISP-QA-*`, and `WISP-SEC-*` identifiers from the foundation documents (`WISP-TS-TEST-004`).

#### Scenario: Trace a test to spec
- **WHEN** a conformance or integration test exercises a critical acceptance scenario
- **THEN** the test or fixture names or comments contain the matching requirement identifiers

### Requirement: Native packaging
Release packaging SHALL produce native desktop artifacts for the supported targets (Windows x86-64, Linux x86-64, macOS ARM64) containing the executable, icons, license notices, default configuration, and the SDK-managed bundled CLI payload. The packaged application SHALL start the native UI before requiring a live provider (`WISP-TS-PKG-001`, `WISP-TS-PKG-003`–`004`).

#### Scenario: First launch from package
- **WHEN** the user launches the packaged application for the first time
- **THEN** the native window appears and the workspace browser and mock provider are usable without completing Copilot login

### Requirement: Clean shutdown and recovery
Shutdown SHALL cancel the active operation, invalidate callbacks, flush canonical state, disconnect providers, and exit after a bounded best-effort timeout. Corrupt or partial state on next start SHALL be reported but SHALL NOT prevent use of other sessions (`WISP-TS-APP-005`, `WISP-TS-PERS-002`).

#### Scenario: Force-quit recovery
- **WHEN** the application is terminated abruptly and restarted
- **THEN** previously completed sessions remain readable and any damaged tail is reported without blocking the rest of the application
