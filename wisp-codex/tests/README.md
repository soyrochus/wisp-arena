# WISP test layout

- `fixtures/`: versioned provider, persistence, workspace, and recovery inputs.
- `conformance/`: requirement-ID and AC-001..AC-012 acceptance checks.
- `integration/`: cross-crate deterministic mock-provider workflows.
- `platform/`: Windows, Linux, and macOS security/package smoke checks.

No fixture may contain credentials, private workspace content, or live-provider output.

