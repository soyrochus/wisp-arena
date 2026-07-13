# WISP Arena

WISP is a lightweight native desktop workbench that gives non-programmers an interface to a local coding agent. It is built on the GitHub Copilot SDK/CLI, with a configurable provider backend and a mock provider for development and testing.

![Mock-up of Wisp](./images/ui-mockup.png)
> UI mock-up of Wisp

This repository is an **arena**: the same application, defined once, implemented four times by four different coding agents. It serves two purposes:

1. Produce a canonical implementation of WISP.
2. Measure and compare how different coding agents perform on the same non-trivial, fully specified task.

## Foundation

The [`foundation/`](foundation/) directory contains the two canonical documents. They are shared by all implementations and **must not be modified, moved, or overridden** by any implementation or agent:

1. [`wisp-functional-definition.md`](foundation/wisp-functional-definition.md)
   Defines the product, users, functional behaviour, interaction model, scope, and acceptance expectations.

2. [`wisp-technical-specification.md`](foundation/wisp-technical-specification.md)
   Defines the Rust architecture, `egui` client, provider adapters, security boundaries, persistence, testing, and packaging requirements.

The functional definition governs user-visible behaviour. The technical specification governs implementation structure. OpenSpec changes inside an implementation may refine implementation details but must not contradict either document.

## Implementations

Each implementation lives in its own top-level directory, named after the coding agent that builds it:

| Directory | Coding agent |
| --- | --- |
| [`wisp-fable/`](wisp-fable/) | Claude Fable |
| [`wisp-codex/`](wisp-codex/) | OpenAI Codex |
| [`wisp-grok/`](wisp-grok/) | Grok |
| [`wisp-copilot/`](wisp-copilot/) | GitHub Copilot |

Note on orthogonality: `wisp-copilot/` is the implementation *built by* GitHub Copilot. This is unrelated to the fact that WISP itself *uses* the Copilot SDK/CLI as an agent backend — per the technical specification the backend is configurable, and every implementation integrates it the same way. The agent that writes the code and the agent the application talks to are independent concerns.

Rules for implementations:

- Each implementation is a complete, self-contained Cargo workspace, built only from the foundation documents.
- Each implementation has its own `openspec/` directory and OpenSpec history.
- Implementations do not share code, depend on each other, or reference each other's OpenSpec changes.
- No implementation adds files to, or edits files in, `foundation/`.

## Repository structure

```text
wisp-arena/
├── README.md
│
├── foundation/                        # canonical, read-only
│   ├── wisp-functional-definition.md
│   └── wisp-technical-specification.md
│
├── wisp-fable/                        # implemented by Claude Fable
├── wisp-codex/                        # implemented by OpenAI Codex
├── wisp-grok/                         # implemented by Grok
└── wisp-copilot/                      # implemented by GitHub Copilot
```

Each `wisp-<agent>/` directory follows the layout required by the technical specification:

```text
wisp-<agent>/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
│
├── openspec/
│   ├── specs/
│   └── changes/
│
├── apps/
│   └── wisp-desktop/
│
├── crates/
│   ├── wisp-domain/
│   ├── wisp-application/
│   ├── wisp-workspace/
│   ├── wisp-persistence/
│   ├── wisp-provider-copilot/
│   ├── wisp-provider-mock/
│   └── wisp-ui-egui/
│
└── tests/
    ├── fixtures/
    ├── conformance/
    └── integration/
```

The exact internal files are defined during implementation. The crate boundaries above are intentional.

## Construction rules

Within each implementation:

- The implementation directory is one Cargo workspace.
- `wisp-domain` contains provider-neutral types and depends on no other WISP crate.
- `wisp-application` coordinates sessions, operations, tools, approvals, and interactions.
- `wisp-workspace` owns safe access to the selected local workspace.
- `wisp-persistence` owns local application and session storage.
- Only `wisp-provider-copilot` may depend on the GitHub Copilot SDK/CLI.
- `wisp-provider-mock` implements the same provider contract without network access.
- `wisp-ui-egui` renders the desktop interface and does not call provider SDKs or execute tools.
- `wisp-desktop` is the composition root that constructs and connects the components.
- The application does not require Node.js, Tauri, Electron, a browser, or an internal HTTP server.
- Opening a workspace must not add WISP metadata to that workspace.

## OpenSpec workflow

Implementation-specific planning belongs under each implementation's own OpenSpec tree:

```text
wisp-<agent>/openspec/changes/<change-id>/
├── proposal.md
├── design.md
├── tasks.md
└── specs/
```

For each change:

1. Read both foundation documents.
2. Create or update the OpenSpec proposal.
3. Record concrete implementation decisions in `design.md`.
4. Break the work into verifiable tasks.
5. Implement within the defined crate boundaries.
6. Run the complete validation suite.
7. Archive the change after acceptance.

The initial implementation should be divided into bounded changes rather than one unstructured generation task.

A practical sequence is:

```text
bootstrap-rust-workspace
implement-native-shell
implement-workspace-and-sessions
implement-interaction-and-approvals
integrate-copilot-backend
harden-security-and-package
```

## Validation

Every implementation must provide a single validation command, run from its own directory, that covers at least:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo build --workspace --release
```

Live backend tests must be opt-in. Normal tests must run with the mock provider and without credentials or network access.

## Completion condition

An implementation is complete when it:

- builds as a native desktop application;
- opens and browses a local workspace;
- creates and restores WISP sessions;
- streams responses through the mock and Copilot providers;
- renders the required central interaction types;
- mediates local reads and writes through WISP-controlled tools;
- requires approval before consequential changes;
- preserves a user-inspectable activity record;
- passes the functional and technical acceptance criteria.

## Comparing implementations

Because all four implementations start from identical, frozen inputs, the arena supports direct comparison of the coding agents across dimensions such as:

- functional and technical acceptance-criteria coverage;
- fidelity to the mandated crate boundaries and construction rules;
- quality and granularity of the OpenSpec change history;
- test depth and validation-suite health;
- code size, clarity, and idiomatic Rust usage;
- number of human interventions required to reach completion.


---

## Contributing & Principles of Participation

Pull requests are welcome. For major changes, open an issue first to discuss the approach.

Please update tests when changing behaviour. The test suite includes unit tests, integration tests, fixture-based tests, and golden output tests — all of which should pass before a pull request is opened.

Everyone is welcome to contribute: open issues, propose pull requests, share ideas, or improve documentation. Participation is open to all, regardless of background or viewpoint.

This project follows the [FOSS Pluralism Manifesto](./FOSS_PLURALISM_MANIFESTO.md), which affirms respect for people, freedom to critique ideas, and space for diverse perspectives.

---

## Copyright and License

Copyright © 2026 Iwan van der Kleijn

Licensed under the [MIT License](https://choosealicense.com/licenses/mit/). See the [LICENSE file](./LICENSE) in the repository.