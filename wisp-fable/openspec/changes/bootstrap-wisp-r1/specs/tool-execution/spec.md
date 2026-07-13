# tool-execution

Tool Broker, workspace gateway, path policy, and the R1 tool set. Covers `WISP-SEC-TOOL-*`, `WISP-FR-TOOL-*`, `WISP-TS-WS-*`, `WISP-TS-TOOL-*`, `WISP-TS-SEC-001..003/-008`, tech spec §14–§15.

## ADDED Requirements

### Requirement: All agent actions pass through the Tool Broker
Every agent-requested local action MUST pass through the WISP Tool Broker; providers never receive unrestricted filesystem or process access. Tool arguments from a provider are untrusted and MUST be validated before execution; execution stays constrained to the active workspace and the applicable permission policy; provider-generated text MUST never be executed because it resembles code or a command. (`WISP-SEC-TOOL-001..004`, `WISP-TS-ARCH-007`, `WISP-TS-ARCH-008`, `WISP-TS-SEC-001`, `WISP-TS-SEC-003`)

#### Scenario: Invalid arguments rejected
- **WHEN** a tool request arrives with arguments that fail schema validation
- **THEN** the tool is not executed and the provider receives a structured validation error

### Requirement: R1 tool set with proposal/mutation separation
WISP SHALL register exactly the WISP-defined tools for R1: `wisp_list_resources`, `wisp_read_resource`, `wisp_search_resources`, `wisp_propose_write`, and `wisp_apply_approved_write`, with parameter schemas generated from or validated against typed Rust structures. `wisp_propose_write` SHALL create a file-change artefact without mutating; `wisp_apply_approved_write` SHALL apply exactly the approved proposal. Delete/move, process execution, and network tools are not exposed in R1. Providers receive structured tool errors, never raw panics. (`WISP-TS-COP-026`, `WISP-TS-COP-027`, tech spec §13.14, §15.3)

#### Scenario: Propose then apply
- **WHEN** the provider proposes a write and the user approves it
- **THEN** WISP applies exactly the approved content to the approved target and returns a structured result to the provider

#### Scenario: Unavailable tool class
- **WHEN** the provider requests deletion of a file
- **THEN** no delete tool exists to execute it and the provider receives a structured unsupported/denied result

### Requirement: Workspace path policy
Every path from a provider is untrusted and MUST pass canonical boundary validation: reject absolute paths and invalid platform prefixes, normalise separators, reject traversal components, resolve against the canonical workspace root, detect symlink/junction escape, verify the final target stays inside the workspace, and revalidate immediately before mutation. String-prefix checks alone are insufficient. Writes use atomic replacement where possible and MUST NOT follow a symlink introduced between approval and execution. (`WISP-TS-WS-001`, `WISP-TS-WS-002`, `WISP-TS-SEC-002`, `WISP-TS-SEC-008`, tech spec §14.2)

#### Scenario: Traversal rejected (WISP-TS-AC-WS-001)
- **WHEN** a provider supplies an absolute path or a path containing `..`
- **THEN** the workspace gateway rejects the request and no file outside the workspace is read or written

#### Scenario: Symlink escape rejected (WISP-TS-AC-WS-002)
- **WHEN** a symlink inside the workspace points outside it and the provider accesses the target
- **THEN** the canonical-boundary check rejects the request

### Requirement: Tool call lifecycle
A tool call SHALL move through the defined states (Requested, Validating, WaitingForApproval, Executing, Completed, Denied, Cancelled, Failed) with exactly one terminal state. The same provider tool-call ID MUST NOT execute more than once, and a failed call SHALL produce a structured failure the operation can handle. (`WISP-TS-TOOL-001`, `WISP-TS-TOOL-002`, `WISP-FR-ERR-010`)

#### Scenario: Duplicate tool-call ID
- **WHEN** the provider re-sends a tool request with an already-executed call ID
- **THEN** the tool does not execute a second time

### Requirement: Tool visibility
Consequential tool activity SHALL be visible in the Activity panel; user-facing failures that affect the active operation SHALL be reported in the main interaction surface; low-level diagnostics MAY stay in the Activity panel. (`WISP-FR-TOOL-001..003`)

#### Scenario: Read appears in activity
- **WHEN** the provider reads a workspace file through a tool
- **THEN** an activity entry records the read with the resource path

### Requirement: Default tool policy
The R1 policy SHALL be: list/read/search of text resources allowed within the workspace without repeated approval; reads of binary content that may be uploaded require explicit context or approval; propose-write always allowed (no mutation); apply-write requires approval; everything outside the workspace denied by default. (functional definition §17.1, tech spec §15.3)

#### Scenario: Read allowed, write gated
- **WHEN** the provider reads a text file and then requests a write in one operation
- **THEN** the read executes without an approval prompt while the write blocks until the user decides
