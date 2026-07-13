# WISP Functional Definition

**Document status:** Draft foundation specification  
**Version:** 0.1.0  
**Date:** 2026-07-12  
**Product:** WISP  
**Companion document:** `architecture-guidelines.md`

---

## 1. Purpose

This document defines the required functional behaviour of WISP. It describes the product from the perspective of its users and establishes the stable product concepts, interaction model, initial scope, non-goals, and acceptance expectations against which an implementation is evaluated.

This document deliberately avoids prescribing internal module structures, Rust traits, storage formats, SDK method calls, or detailed dependency choices. Those matters belong in `architecture-guidelines.md` and in implementation-specific OpenSpec changes.

WISP implementations MUST satisfy this document unless an approved specification change explicitly modifies it.

---

## 2. Product definition

WISP is a lightweight desktop application that allows a user to work with an enterprise-approved AI agent against resources in a selected local workspace.

WISP combines:

- a resource browser for local files and folders;
- a persistent conversational interaction surface;
- structured and interactive agent output;
- controlled access to local capabilities;
- explicit approval of consequential actions; and
- an inspectable activity record.

WISP is designed primarily for knowledge workers rather than software developers. Typical users include engagement managers, analysts, consultants, project managers, administrative staff, and other professionals who work with local documents, notes, reports, spreadsheets, presentations, diagrams, or project folders.

WISP may also inspect source code, but source code is treated as one resource type among many. WISP is not an integrated development environment.

### 2.1 Meaning of “local”

For WISP, **local** means that:
computer;
- the user explicitly selects the workspace to which WISP is granted access;
- workspace access is mediated by the local application;
- the desktop application runs on the user’s 
- local tools are invoked through the local application;
- approval decisions are made and enforced locally;
- user preferences and WISP-owned session state are stored locally by default.

“Local” does not necessarily mean that model inference occurs on the user’s computer. A configured provider may communicate with a remote model or agent service through an approved enterprise account.

WISP MUST clearly distinguish local application operation from remote provider processing. It MUST NOT imply offline or on-device inference when the active provider is remote.

---

## 3. Normative language

The terms **MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT**, and **MAY** are normative:

- **MUST** indicates a mandatory requirement.
- **MUST NOT** indicates a prohibited behaviour.
- **SHOULD** indicates expected behaviour unless an implementation documents a justified exception.
- **SHOULD NOT** indicates behaviour that is normally undesirable but may be justified in a specific implementation.
- **MAY** indicates optional behaviour.

Functional requirements use the prefix `WISP-FR`. Security-relevant functional requirements use the prefix `WISP-SEC`. Quality-related user-visible requirements use the prefix `WISP-QA`.

---

## 4. Core terminology

### 4.1 Workspace

A **workspace** is one local directory explicitly selected by the user. The workspace defines the normal resource boundary within which WISP may browse, preview, reference, and, subject to policy and approval, modify files.

A workspace is not equivalent to a software repository. It may contain any type of project or working material.

### 4.2 Resource

A **resource** is a file or directory within the active workspace.

A resource is identified to the user by its workspace-relative path. Internal provider identifiers MUST NOT replace workspace-relative paths in the normal interface.

### 4.3 Session

A **session** is a persistent WISP-owned interaction history containing user messages, assistant output, selected resources, structured artefacts, approval decisions, operation status, and provider identity.

A session is independent of any provider-specific session identifier. WISP may retain a provider-specific continuation reference, but the WISP session remains the canonical user-visible record.

### 4.4 Provider

A **provider** is an installed or configured agent runtime made available through WISP. Examples may include GitHub Copilot or another approved agent implementation.

The provider is distinct from the selected model. A provider may expose one or more models.

### 4.5 Agent operation

An **agent operation** is one active request-response cycle initiated by the user, including any intermediate tool calls, approvals, structured questions, progress updates, and final result.

### 4.6 Tool

A **tool** is a host-controlled capability that an agent may request, such as reading a file, writing a file, searching resources, or executing an approved local process.

The provider requests tools. WISP decides whether and how those tools are executed.

### 4.7 Artefact

An **artefact** is structured content produced by an agent and rendered by WISP. Examples include Markdown, tables, diagrams, forms, progress displays, file changes, notifications, and approval requests.

### 4.8 Interaction request

An **interaction request** is a structured request from the active operation that requires a user response before the operation can continue. An approval request is a specialised interaction request.

### 4.9 Activity entry

An **activity entry** is a user-inspectable record of an observable operation, such as a file read, a tool invocation, a provider error, or an approval decision.

Activity entries describe observable events and actions. They do not represent hidden model reasoning.

---

## 5. Product goals

WISP has the following product goals.

### 5.1 Accessible agent interaction

A user who does not understand terminals, source trees, API keys, or SDKs must be able to open a workspace and use an approved AI agent through a conventional desktop interface.

### 5.2 Local resource awareness

The agent must be able to work with resources explicitly selected or made available by the user, without requiring those resources to be manually copied into a separate chat application.

### 5.3 Controlled agency

The agent may request local actions, but WISP retains control of tools, workspace access, permission decisions, and execution.

### 5.4 Provider independence

The normal user experience must not depend on one provider’s vocabulary, event types, or user-interface protocol.

### 5.5 Transparent operation

The user must be able to see which provider is active, which resources are being used, which consequential actions are requested, and what observable operations occurred.

### 5.6 Lightweight scope

WISP should provide a focused agent workbench rather than accumulate the feature set of an IDE, document-management platform, or workflow engine.

---

## 6. Non-goals

WISP is not intended to be:

- an integrated development environment;
- a source-code editor replacement;
- a debugger;
- a terminal replacement;
- a Git client;
- a general-purpose workflow orchestration platform;
- a multi-user collaboration server;
- a remote agent control plane;
- an unrestricted shell around a language model;
- an extension marketplace;
- a general document-management system;
- a guarantee of offline or on-device inference;
- a mechanism for exposing hidden chain-of-thought or private model reasoning.

An implementation MUST NOT add substantial IDE, terminal, or orchestration functionality merely because the selected provider is designed for coding tasks.

---

## 7. Target users and representative use cases

### 7.1 Primary users

WISP is intended for users who work with structured or unstructured local information but may not be technically specialised.

The interface MUST NOT assume knowledge of:

- repository structures;
- command-line tools;
- model context windows;
- provider session identifiers;
- tool-call protocols;
- JSON schemas;
- software build systems.

### 7.2 Representative use cases

WISP should support workflows such as:

- reviewing a folder of project documents and summarising the current state;
- comparing versions of a report, proposal, or agreement;
- extracting actions, risks, decisions, or unanswered questions from notes;
- analysing a set of résumés or profiles against stated criteria;
- preparing a report from several local sources;
- producing a table or diagram from workspace content;
- answering questions about a project folder;
- creating or updating a file after explicit approval;
- completing a structured form requested by the agent;
- inspecting which files and tools the agent used;
- analysing source code or configuration as ordinary workspace material.

These use cases are illustrative. They do not constrain WISP to one business domain.

---

## 8. Application shell and layout

WISP uses a three-region desktop layout with a compact application header. The
[WISP UI mock-up](../images/ui-mockup.png) is the leading product reference for
the workbench's information architecture, visual hierarchy, component grouping,
density, spacing, and interaction placement. Implementations may adapt exact
measurements to native rendering and platform conventions, but MUST preserve the
mock-up's recognizable composition unless a safety, accessibility, or explicit
functional requirement takes precedence.

```text
┌────────────────────────────────────────────────────────────────────────────┐
│ Workspace · Session · Provider / Model · Status · Controls                │
├───────────────────┬────────────────────────────────────┬───────────────────┤
│ Resources         │ Main interaction surface           │ Activity          │
│                   │                                    │                   │
│ Workspace tree    │ Conversation                       │ Tool operations   │
│ Search/filter     │ Agent responses                    │ File access       │
│ Selection         │ Forms and tables                   │ Provider events   │
│ Preview           │ Diagrams and file changes          │ Diagnostics       │
│                   │ Approvals                          │ Warnings          │
│                   │                                    │                   │
│ Expanded by       │ Composer fixed at the bottom       │ Collapsed by      │
│ default           │                                    │ default           │
└───────────────────┴────────────────────────────────────┴───────────────────┘
```

### 8.1 Header

The header MUST make the following information and controls available without occupying excessive vertical space:

- active workspace name;
- active session title;
- active provider identity;
- active model identity, when known;
- provider connection or operation status;
- creation or selection of sessions;
- access to workspace actions;
- toggles for the Resources and Activity panels;
- one compact appearance control offering System, Light, and Dark modes;
- access to settings.

`WISP-FR-UI-001` — The active workspace, session, provider, and provider status MUST be visible or directly accessible from the application header.

`WISP-FR-UI-010` — One simple, visually restrained appearance control MUST be available directly in the header, without opening a settings dialog. It MUST offer System, Light, and Dark modes without presenting three persistent top-bar buttons.

### 8.2 Resources panel

The Resources panel appears on the left.

`WISP-FR-UI-002` — The Resources panel MUST be expanded by default after a workspace is opened.

`WISP-FR-UI-003` — The Resources panel MUST be collapsible so that the main interaction surface can use the available width.

### 8.3 Main interaction surface

The central area is the primary working surface.

`WISP-FR-UI-004` — The main interaction surface MUST receive the largest share of available application width.

`WISP-FR-UI-005` — The main interaction surface MUST contain the chronological session history, agent responses, structured artefacts, interaction requests, and approval requests.

`WISP-FR-UI-013` — Messages, streaming output, progress, structured artefacts, forms, approvals, errors, and resolved outcomes MUST appear in one ordered interaction timeline at the point where they occur. They MUST NOT be rendered as separate type-grouped batches.

`WISP-FR-UI-014` — Resolved approvals and interaction requests MUST remain visible in session history as inert outcome cards, subject to the configured retention policy.

`WISP-FR-UI-006` — The message composer MUST remain available at the bottom of the main interaction surface while the session history scrolls above it.

### 8.4 Activity panel

The Activity panel appears on the right.

`WISP-FR-UI-007` — The Activity panel MUST be collapsed by default.

`WISP-FR-UI-008` — The Activity panel MUST be expandable without replacing or obscuring the main interaction history.

`WISP-FR-UI-009` — Actionable approval and input requests MUST NOT be placed only in the Activity panel.

When expanded, Activity SHOULD follow the mock-up's compact semantic timeline: recognizable status icons, plain-language summaries, relevant targets, timestamps, progress or pending emphasis, and chronological grouping such as Today and Earlier. Raw enum names or unformatted JSON MUST remain secondary diagnostic detail.

### 8.5 Responsive resizing

`WISP-QA-UI-001` — The user MUST be able to resize the application window without losing access to the composer, active interaction request, or panel controls.

`WISP-QA-UI-002` — When horizontal space is limited, the side panels SHOULD collapse before the main interaction surface becomes unusable.

### 8.6 Appearance and visual style

WISP provides System, Light, and Dark appearance modes.

`WISP-FR-UI-011` — WISP MUST implement System, Light, and Dark appearance modes. System follows the operating-system preference where the platform exposes one and falls back predictably when it does not.

`WISP-FR-UI-012` — Switching appearance mode MUST take effect immediately, without restarting the application. System mode SHOULD respond to an operating-system appearance change during the session when the native integration reports it.

`WISP-QA-UI-003` — The visual style MUST align recognizably with the leading mock-up: minimalist and sharp, with restrained blue, green, and amber accents; consistent typography and iconography; flat surfaces; subtle borders, elevation, and rounding; and clear primary-action hierarchy. Pixel-perfect reproduction is not required, but a stock-widget or engineering-console presentation is not conformant.

`WISP-QA-UI-004` — The header SHOULD remain a single compact row at the reference desktop size. Workspace identity belongs toward the leading edge, session identity remains visually central, and provider/model/status plus compact utilities belong toward the trailing edge.

`WISP-QA-UI-005` — The central workbench MUST use purpose-built native cards for progress, proposed content, forms, approvals, and recoverable errors rather than exposing raw domain or provider structures.

---

## 9. Application startup and lifecycle

### 9.1 First launch

On first launch, WISP MUST present a clear path to selecting a workspace and configuring or selecting an available provider.

`WISP-FR-APP-001` — WISP MUST remain usable in a demonstration or development mode with a mock provider when no real provider is configured.

### 9.2 Subsequent launch

`WISP-FR-APP-002` — WISP SHOULD attempt to restore the last active workspace and session on startup.

`WISP-FR-APP-003` — If the previous workspace no longer exists or is inaccessible, WISP MUST explain the condition and allow the user to select another workspace.

`WISP-FR-APP-004` — Failure to restore a previous provider session MUST NOT prevent the user from opening the WISP-owned session history.

### 9.3 Shutdown

`WISP-FR-APP-005` — WISP MUST preserve completed session history and user preferences during ordinary application shutdown.

`WISP-FR-APP-006` — If an operation is active when WISP is closed, the application MUST either request confirmation or cancel the local operation cleanly before exit.

---

## 10. Workspace management

### 10.1 Opening a workspace

`WISP-FR-WS-001` — The user MUST be able to select a local directory through a native directory-selection dialog.

`WISP-FR-WS-002` — After selection, WISP MUST clearly display the active workspace name and path.

`WISP-FR-WS-003` — WISP MUST NOT silently broaden the selected workspace boundary to a parent directory or another location.

`WISP-FR-WS-004` — Opening a workspace MUST NOT by itself create or modify ordinary user files within that workspace.

WISP SHOULD store its application metadata in the operating system’s application-data location rather than polluting the selected workspace. An implementation MAY create workspace-local metadata only when explicitly required by a future specification and clearly disclosed to the user.

### 10.2 Recent workspaces

`WISP-FR-WS-005` — WISP SHOULD maintain a bounded list of recently opened workspaces.

`WISP-FR-WS-006` — The user MUST be able to reopen a recent workspace without manually browsing to it again.

`WISP-FR-WS-007` — Inaccessible recent workspaces MUST be identified as unavailable rather than causing startup failure.

### 10.3 Switching and closing

`WISP-FR-WS-008` — The user MUST be able to close the active workspace.

`WISP-FR-WS-009` — The user MUST be able to switch to another workspace.

`WISP-FR-WS-010` — When switching workspaces during an active operation, WISP MUST prevent state loss by requiring the operation to be completed, cancelled, or explicitly abandoned.

### 10.4 Workspace refresh

`WISP-FR-WS-011` — The user MUST be able to refresh the resource view.

`WISP-FR-WS-012` — WISP SHOULD detect relevant external file changes and update the resource view without requiring an application restart.

---

## 11. Resource browsing

### 11.1 Resource tree

`WISP-FR-RES-001` — WISP MUST display workspace files and directories in a hierarchical tree.

`WISP-FR-RES-002` — The user MUST be able to expand and collapse directories.

`WISP-FR-RES-003` — Large directory trees SHOULD be loaded incrementally rather than fully enumerated before the interface becomes usable.

`WISP-FR-RES-004` — Directories SHOULD be shown before files at the same tree level, with stable and predictable sorting.

`WISP-FR-RES-005` — WISP SHOULD hide internal application metadata and common transient build or dependency directories by default, while allowing an advanced user to reveal them when appropriate.

### 11.2 Filtering and search

`WISP-FR-RES-006` — The Resources panel MUST provide a way to filter visible resources by name or workspace-relative path.

`WISP-FR-RES-007` — Filtering MUST be case-insensitive unless the user’s platform conventions strongly require otherwise.

`WISP-FR-RES-008` — WISP MAY provide full-text search as an advanced capability, but full-text indexing is not required for the initial implementation.

### 11.3 Resource preview

`WISP-FR-RES-009` — The user MUST be able to preview supported resources without opening an external application.

`WISP-FR-RES-010` — The preview MUST identify the resource path, type, and size when known.

`WISP-FR-RES-011` — Plain text, Markdown, and common structured text formats MUST be previewable in the initial implementation.

`WISP-FR-RES-012` — Common raster image formats SHOULD be previewable in the initial implementation.

`WISP-FR-RES-013` — When a resource cannot be rendered, WISP MUST show understandable metadata and state whether the resource can still be supplied to the active provider or processed through an available tool.

`WISP-FR-RES-014` — WISP MUST NOT attempt to render arbitrary file contents as executable UI.

The initial implementation is not required to provide native editing or pixel-perfect rendering of PDF, DOCX, XLSX, or PPTX files. It SHOULD permit such resources to be selected and processed when the configured provider or a registered extraction tool supports them.

### 11.4 Resource context selection

`WISP-FR-CTX-001` — The user MUST be able to select one or more files as explicit context for the active session.

`WISP-FR-CTX-002` — The user SHOULD be able to select a directory as a contextual focus point.

`WISP-FR-CTX-003` — Selected resources MUST be visible as compact chips within or immediately above the composer before a message is submitted. Each chip SHOULD distinguish the file name from its workspace-relative parent path.

`WISP-FR-CTX-004` — The user MUST be able to remove an individual selected resource from its chip before submission and SHOULD be able to clear all selected resources with one explicit action.

`WISP-FR-CTX-005` — Every submitted user message MUST retain a record of the explicit resource context attached to it.

`WISP-FR-CTX-006` — WISP MUST NOT imply that every file in the workspace is automatically sent to the provider.

### 11.5 Resource actions

The Resources panel MAY expose convenience actions such as:

- ask about this resource;
- summarise this resource;
- compare with another selected resource;
- copy workspace-relative path;
- reveal in the operating system file manager.

These actions MUST resolve to ordinary WISP interactions and MUST NOT bypass the normal provider, tool, or approval mechanisms.

---

## 12. Session management

### 12.1 Session lifecycle

`WISP-FR-SES-001` — The user MUST be able to create a new session within the active workspace.

`WISP-FR-SES-002` — The user MUST be able to switch between sessions associated with the active workspace.

`WISP-FR-SES-003` — The user MUST be able to rename a session.

`WISP-FR-SES-004` — The user MUST be able to delete a session after confirmation.

`WISP-FR-SES-005` — Sessions MUST persist across application restarts.

`WISP-FR-SES-006` — Sessions SHOULD be ordered by recent activity by default.

### 12.2 Session ownership

`WISP-FR-SES-007` — The WISP session history MUST remain available even when the original provider is unavailable.

`WISP-FR-SES-008` — Provider-specific session identifiers MUST NOT be exposed as the primary session identity in the normal user interface.

`WISP-FR-SES-009` — A session MUST record the provider and model used for each agent operation when that information is available.

### 12.3 Session state

A session SHOULD retain:

- user and assistant messages;
- selected-resource context;
- produced artefacts;
- approval requests and decisions;
- operation terminal states;
- provider and model identity;
- meaningful activity history;
- user-visible errors.

Temporary UI details, such as the precise scroll position, MAY be retained but are not required.

---

## 13. Provider and model management

### 13.1 Provider visibility

`WISP-FR-PROV-001` — WISP MUST display the active provider identity.

`WISP-FR-PROV-002` — WISP MUST display the active model identity when the provider reports it.

`WISP-FR-PROV-003` — WISP MUST display provider state using understandable terms such as unavailable, connecting, ready, working, authentication required, or error.

### 13.2 Provider selection

`WISP-FR-PROV-004` — When more than one provider is configured, the user MUST be able to select the provider for a new session or operation.

`WISP-FR-PROV-005` — Provider selection MUST NOT require the user to understand SDK implementation details.

`WISP-FR-PROV-006` — WISP MAY limit provider switching within an existing session when the providers cannot share continuation state, but the limitation MUST be explicit.

### 13.3 Authentication

`WISP-FR-PROV-007` — WISP MUST clearly indicate when authentication is required.

`WISP-FR-PROV-008` — Normal users SHOULD be able to authenticate through a provider-supported interactive flow or enterprise-approved credential mechanism.

`WISP-FR-PROV-009` — WISP MUST NOT require ordinary users to edit application source files or raw configuration files to authenticate.

`WISP-FR-PROV-010` — WISP MUST NOT display secret tokens in the ordinary interface or activity history.

### 13.4 Capability differences

Providers may differ in support for structured output, tool calling, attachments, model selection, usage reporting, or cancellation.

`WISP-FR-PROV-011` — WISP MUST handle unsupported provider capabilities explicitly rather than silently presenting a non-functional control.

`WISP-FR-PROV-012` — A provider-specific limitation MUST be presented as a limitation of the active provider, not as a universal WISP limitation.

---

## 14. Conversation and agent operations

### 14.1 Message composition

`WISP-FR-CHAT-001` — The user MUST be able to enter a text request in the composer.

`WISP-FR-CHAT-002` — The composer MUST clearly show selected resource context.

`WISP-FR-CHAT-003` — WISP SHOULD support multi-line input.

`WISP-FR-CHAT-004` — The user MUST be able to submit through an explicit send action and a conventional keyboard shortcut.

`WISP-FR-CHAT-005` — Empty messages MUST NOT be submitted unless they are accompanied by a valid structured interaction response.

### 14.2 Streaming response

`WISP-FR-CHAT-006` — WISP MUST display incremental assistant output when the active provider supports streaming.

`WISP-FR-CHAT-007` — WISP MUST distinguish in-progress output from completed output.

`WISP-FR-CHAT-008` — Partial output received before cancellation or failure SHOULD remain visible and be marked as incomplete.

### 14.3 Operation status

An agent operation may move through the following user-visible states:

- queued;
- running;
- waiting for approval;
- waiting for user input;
- waiting for a tool;
- completed;
- cancelled;
- failed.

`WISP-FR-OP-001` — The current operation state MUST be visible.

`WISP-FR-OP-002` — A completed, cancelled, or failed operation MUST have an unambiguous terminal state.

`WISP-FR-OP-003` — WISP MUST NOT continue to present an operation as active after a local cancellation has been accepted.

### 14.4 Cancellation

`WISP-FR-OP-004` — The user MUST be able to cancel an active operation.

`WISP-FR-OP-005` — Cancellation MUST stop further local tool execution for that operation where technically possible.

`WISP-FR-OP-006` — If the provider cannot confirm cancellation, WISP MUST still place the local operation in a cancelled state and ignore late results except for diagnostic logging.

### 14.5 Concurrency

The initial implementation MAY restrict WISP to one active agent operation at a time across the application.

`WISP-FR-OP-007` — When the implementation enforces a concurrency limit, the interface MUST explain why another operation cannot be started.

`WISP-FR-OP-008` — Pending approvals or interaction requests MUST remain associated with the correct session and operation.

---

## 15. Agent output and structured artefacts

WISP is not limited to conversational text. The main interaction surface must support a controlled set of structured artefacts.

### 15.1 General artefact requirements

`WISP-FR-ART-001` — Every structured artefact MUST have a stable identity within the session.

`WISP-FR-ART-002` — WISP MUST validate artefact data before rendering it.

`WISP-FR-ART-003` — Unsupported artefacts MUST fall back to a safe textual or diagnostic representation.

`WISP-FR-ART-004` — Provider-generated executable code MUST NOT be treated as trusted application UI.

`WISP-FR-ART-005` — Interactive artefacts MUST return structured responses to the requesting operation.

### 15.2 Formatted text

`WISP-FR-ART-TEXT-001` — WISP MUST render Markdown or an equivalent safe formatted-text representation.

`WISP-FR-ART-TEXT-002` — Code blocks, when present, MUST be visually distinguishable and copyable.

`WISP-FR-ART-TEXT-003` — Links MUST be visibly identifiable and MUST require ordinary user action before opening an external destination.

### 15.3 Progress

`WISP-FR-ART-PROG-001` — WISP MUST be able to show a progress artefact for a multi-step operation.

`WISP-FR-ART-PROG-002` — A progress artefact SHOULD support updates without creating a new unrelated message for every update.

`WISP-FR-ART-PROG-003` — Progress wording MUST distinguish known progress from indeterminate activity.

### 15.4 Notifications

`WISP-FR-ART-NOT-001` — WISP MUST support informational, warning, success, and error notifications within the main interaction history.

`WISP-FR-ART-NOT-002` — A notification requiring user action MUST expose that action in the main interaction surface.

### 15.5 Tables

`WISP-FR-ART-TBL-001` — WISP SHOULD render structured tabular data as a table rather than plain aligned text.

`WISP-FR-ART-TBL-002` — Tables SHOULD remain readable when wider than the central panel through scrolling, column sizing, or an alternative expanded view.

`WISP-FR-ART-TBL-003` — The user SHOULD be able to copy table content in a conventional format.

### 15.6 Forms

`WISP-FR-ART-FORM-001` — WISP MUST support structured forms containing labelled fields.

The initial form field set SHOULD include:

- short text;
- long text;
- single choice;
- multiple choice;
- boolean confirmation;
- numeric input;
- date input when supported by the UI toolkit.

`WISP-FR-ART-FORM-002` — Forms MUST distinguish required and optional fields.

`WISP-FR-ART-FORM-003` — WISP MUST apply declared validation before submission.

`WISP-FR-ART-FORM-004` — A form MUST provide submit and cancel actions.

`WISP-FR-ART-FORM-005` — Submitted values MUST be recorded in the session in a user-readable form and returned to the requesting operation as structured data.

### 15.7 Diagrams

`WISP-FR-ART-DIA-001` — WISP SHOULD support diagrams represented through a safe declarative format or pre-rendered image.

`WISP-FR-ART-DIA-002` — Diagram rendering MUST NOT execute arbitrary provider-supplied scripts.

`WISP-FR-ART-DIA-003` — When a diagram cannot be rendered, WISP MUST preserve a readable source or textual description.

### 15.8 File previews and proposed changes

`WISP-FR-ART-FILE-001` — WISP SHOULD render a file preview or proposed file change as a dedicated artefact.

`WISP-FR-ART-FILE-002` — A proposed modification MUST identify the target workspace-relative path.

`WISP-FR-ART-FILE-003` — Where practical, WISP SHOULD show a before-and-after comparison or diff before approval.

`WISP-FR-ART-FILE-004` — Displaying a proposed change MUST NOT itself modify the file.

### 15.9 Approval artefacts

Approval artefacts are defined in Section 17. They MUST appear in the main interaction surface and remain tied to the operation that requested them.

---

## 16. Tool access

### 16.1 General principle

Agents do not directly own local capabilities. They request tools from WISP.

`WISP-SEC-TOOL-001` — Every agent-requested local action MUST pass through a WISP-controlled tool mechanism.

`WISP-SEC-TOOL-002` — Tool arguments received from a provider MUST be treated as untrusted input.

`WISP-SEC-TOOL-003` — WISP MUST validate tool arguments before execution.

`WISP-SEC-TOOL-004` — Tool execution MUST remain constrained to the active workspace and the applicable permission policy.

### 16.2 Initial tool classes

The initial WISP implementation MUST support at least:

- list directory contents;
- read a supported workspace file;
- search resource names or paths;
- write or replace a workspace file after approval.

The initial implementation MAY additionally support:

- create directory;
- move resource;
- delete resource;
- execute an approved local command;
- invoke a document extraction tool;
- access an approved external connector;
- perform an approved network request.

### 16.3 Tool result visibility

`WISP-FR-TOOL-001` — Consequential tool activity MUST be visible in the Activity panel.

`WISP-FR-TOOL-002` — User-facing failures MUST be reported in the main interaction surface when they affect the active operation.

`WISP-FR-TOOL-003` — Low-level tool diagnostics MAY remain in the Activity panel.

---

## 17. Permissions and approvals

### 17.1 Default policy

The initial functional policy is conservative:

- reading ordinary resources within the active workspace MAY be allowed without repeated approval;
- writing or replacing a resource requires approval unless a current-session permission already permits it;
- creating a resource requires approval unless a current-session permission already permits it;
- moving or deleting a resource requires approval;
- executing a local process requires approval;
- agent-initiated network access through a tool requires approval or an explicit preconfigured policy;
- access outside the workspace is denied by default.

Provider communication required to submit the user’s message to the selected remote provider is not treated as an agent-requested network tool. WISP MUST nevertheless make clear that the provider is remote when applicable.

### 17.2 Approval presentation

`WISP-SEC-APP-001` — An approval request MUST appear in the main interaction surface.

`WISP-SEC-APP-002` — The approval request MUST identify the requested action in plain language.

`WISP-SEC-APP-003` — The approval request MUST identify relevant targets, such as the workspace-relative file path or command.

`WISP-SEC-APP-004` — The approval request SHOULD state why the operation requested the action when that information is available.

`WISP-SEC-APP-005` — The approval request MUST identify the requesting provider.

### 17.3 Approval choices

The initial implementation SHOULD provide:

- **Allow once**;
- **Allow for this session** when the action class can be safely scoped;
- **Reject**.

`WISP-SEC-APP-006` — WISP MUST NOT execute the requested action before approval is granted.

`WISP-SEC-APP-007` — Rejection MUST prevent execution and return a structured denial to the active operation.

`WISP-SEC-APP-008` — Session-scoped approval MUST expire when the session ends or WISP is restarted, unless a future specification explicitly defines persisted policies.

`WISP-SEC-APP-009` — WISP MUST record the approval decision, scope, target, provider, and operation in the session activity history.

### 17.4 Approval integrity

`WISP-SEC-APP-010` — An approval granted for one action MUST NOT be reused for a materially different action.

`WISP-SEC-APP-011` — If the action changes while approval is pending, the original request MUST be invalidated and a new approval requested.

`WISP-SEC-APP-012` — An expired or cancelled operation MUST invalidate its pending approvals.

---

## 18. Activity and operational transparency

### 18.1 Activity categories

The Activity panel SHOULD include meaningful entries for:

- provider connection and authentication state;
- operation start and completion;
- file reads and writes;
- tool requests and results;
- approval requests and decisions;
- external process execution;
- agent-requested network activity;
- warnings and errors;
- operation timing;
- usage information when reported by the provider.

### 18.2 User-facing behaviour

`WISP-FR-ACT-001` — Activity entries MUST be ordered by time.

`WISP-FR-ACT-002` — Activity entries MUST identify the associated session and operation where relevant.

`WISP-FR-ACT-003` — Security-relevant actions MUST be distinguishable from ordinary informational entries.

`WISP-FR-ACT-004` — The Activity panel SHOULD allow the user to expand an entry to view technical details.

`WISP-FR-ACT-005` — Raw provider logs MUST NOT be the only representation of an important event.

`WISP-FR-ACT-006` — Secret values MUST be redacted from the Activity panel.

`WISP-FR-ACT-008` — Ordinary Activity presentation MUST use semantic labels, status icons, relevant workspace-relative targets, and human-readable timestamps. Debug enum names and raw structured payloads MAY appear only in expandable details.

`WISP-FR-ACT-009` — The Activity panel SHOULD group recent and older entries in a compact timeline while retaining exact chronological ordering and an explicit path to the full log.

### 18.3 Reasoning boundary

`WISP-FR-ACT-007` — WISP MUST NOT describe hidden provider reasoning as an audited fact.

The Activity panel records observable operations, messages intentionally exposed by the provider, and WISP-controlled actions. It does not claim access to private chain-of-thought.

---

## 19. Settings and preferences

### 19.1 User preferences

WISP SHOULD provide settings for:

- light, dark, or system appearance;
- default panel visibility;
- recently used provider and model;
- ignored or hidden resource patterns;
- activity-detail level;
- approved provider configuration.

`WISP-FR-SET-001` — User preferences MUST persist across application restarts.

`WISP-FR-SET-002` — Settings intended for ordinary users MUST be available through the graphical interface.

`WISP-FR-SET-003` — Advanced configuration MAY use files or environment variables, but the application MUST clearly distinguish advanced administration from ordinary usage.

### 19.2 Credentials

`WISP-SEC-CRED-001` — WISP MUST NOT store credentials in workspace files.

`WISP-SEC-CRED-002` — WISP MUST NOT display complete credentials after they are entered.

`WISP-SEC-CRED-003` — WISP SHOULD use the operating system’s credential facility or an equivalent secure store when persistent credentials are required.

---

## 20. Persistence and continuity

### 20.1 Canonical WISP state

WISP owns the canonical user-visible session record.

`WISP-FR-PERS-001` — Completed user and assistant messages MUST persist across restarts.

`WISP-FR-PERS-002` — Produced artefacts that remain relevant to the conversation MUST persist or be reproducibly represented in the session history.

`WISP-FR-PERS-003` — Approval decisions and consequential tool outcomes MUST persist with the session activity history.

`WISP-FR-PERS-004` — The active workspace and most recently active session SHOULD be restored on startup.

`WISP-FR-PERS-005` — Provider-specific continuation data MAY be retained, but loss of that data MUST NOT erase the WISP session history.

### 20.2 Workspace cleanliness

`WISP-FR-PERS-006` — WISP-owned session and application state SHOULD be stored outside the user’s selected workspace.

`WISP-FR-PERS-007` — WISP MUST NOT write hidden metadata into a workspace merely because the workspace was opened.

### 20.3 Corruption and migration

`WISP-QA-PERS-001` — Failure to load one damaged session MUST NOT prevent the application from opening other sessions or workspaces.

`WISP-QA-PERS-002` — When stored state cannot be read, WISP MUST report the problem without silently discarding user history.

`WISP-QA-PERS-003` — A future incompatible state-format change MUST provide an explicit migration or a clear compatibility error.

---

## 21. Error handling and recovery

### 21.1 General behaviour

`WISP-FR-ERR-001` — Errors affecting the current user action MUST be shown in the main interaction surface.

`WISP-FR-ERR-002` — Technical details MAY be available in the Activity panel or an expandable details view.

`WISP-FR-ERR-003` — Error messages MUST explain what failed and what the user can reasonably do next.

`WISP-FR-ERR-004` — Errors MUST NOT expose secret credentials or unrestricted internal paths unnecessarily.

### 21.2 Provider errors

WISP MUST handle at least:

- provider unavailable;
- authentication required or failed;
- provider session expired;
- unsupported model;
- malformed provider response;
- provider timeout;
- cancellation failure;
- provider-side tool failure.

`WISP-FR-ERR-005` — A provider failure MUST NOT corrupt the workspace.

`WISP-FR-ERR-006` — A provider failure MUST NOT make the WISP-owned session history unreadable.

`WISP-FR-ERR-007` — When provider continuation fails, WISP SHOULD allow the user to start a new provider operation using the visible WISP history where the provider supports it.

### 21.3 Workspace errors

WISP MUST handle at least:

- workspace removed or renamed;
- permission denied;
- file removed while selected;
- file changed while previewed;
- resource too large for preview;
- unsupported file encoding or format;
- insufficient disk space during a write.

`WISP-FR-ERR-008` — If a selected resource no longer exists, WISP MUST mark it unavailable and allow the user to remove it from context.

`WISP-FR-ERR-009` — If a target file changes after a proposed modification was produced, WISP MUST warn the user before applying the stale proposal.

### 21.4 Tool and approval errors

`WISP-FR-ERR-010` — A failed tool call MUST produce a structured failure that the active operation can handle.

`WISP-FR-ERR-011` — Rejected approval is a normal operation outcome and MUST NOT be presented as an application crash.

`WISP-FR-ERR-012` — If an approval request cannot be safely interpreted, WISP MUST reject it rather than guess the user’s intention.

---

## 22. Privacy and data control

### 22.1 Resource disclosure

`WISP-SEC-DATA-001` — WISP MUST clearly distinguish resources explicitly selected as message context from resources merely visible in the workspace.

`WISP-SEC-DATA-002` — WISP MUST NOT claim that only explicitly selected files are disclosed when an active provider or tool is configured to browse the wider workspace.

`WISP-SEC-DATA-003` — The user MUST be able to inspect which resources were read during an operation through the Activity panel.

### 22.2 Remote processing

`WISP-SEC-DATA-004` — When the active provider is remote, WISP MUST identify it as remote or cloud-backed in provider details.

`WISP-SEC-DATA-005` — WISP SHOULD provide a concise explanation of the categories of data that may be sent to the provider.

`WISP-SEC-DATA-006` — Provider privacy terms and enterprise policy are external to WISP, but WISP MUST NOT obscure which provider account is active.

### 22.3 Logs and retention

`WISP-SEC-DATA-007` — Activity records MUST avoid storing complete secrets.

`WISP-SEC-DATA-008` — WISP SHOULD allow users or administrators to clear local session and activity data.

`WISP-SEC-DATA-009` — Diagnostic logging SHOULD have bounded retention.

---

## 23. Accessibility and usability

### 23.1 Keyboard operation

`WISP-QA-ACC-001` — Core actions MUST be reachable by keyboard, including message submission, cancellation, session selection, panel toggling, and approval decisions.

`WISP-QA-ACC-002` — Keyboard focus MUST remain visible.

`WISP-QA-ACC-003` — An approval MUST NOT be granted through an ambiguous default keyboard action.

### 23.2 Readability

`WISP-QA-ACC-004` — Text and controls MUST remain readable in System, Light, and Dark appearance modes.

`WISP-QA-ACC-005` — Status MUST NOT be communicated through colour alone.

`WISP-QA-ACC-006` — Error, warning, approval, and success states MUST have distinct labels or icons in addition to visual styling.

### 23.3 Non-technical language

`WISP-QA-USAB-001` — Normal interface text MUST prefer user-oriented terms such as workspace, file, session, provider, and action over SDK-specific terms.

`WISP-QA-USAB-002` — Technical diagnostics MAY expose provider-specific language in expanded details but MUST NOT dominate the normal workflow.

`WISP-QA-USAB-003` — The interface MUST avoid presenting source-code-oriented actions as the default when the workspace contains ordinary business documents.

---

## 24. Initial implementation profile — WISP R1

This section defines the minimum functional scope for the first implementation. The broader requirements in this document describe the product direction; R1 requirements determine the first executable milestone.

### 24.1 Required R1 capabilities

WISP R1 MUST provide:

1. A native desktop application window.
2. A compact header showing workspace, session, provider, model when known, and status.
3. A three-region layout:
   - Resources panel expanded by default;
   - central interaction surface;
   - Activity panel collapsed by default.
4. Native selection of one local workspace directory.
5. A hierarchical resource tree with incremental folder expansion.
6. Resource filtering by name or path.
7. Preview of plain text, Markdown, common structured text, and common image files.
8. Selection of one or more files as explicit message context.
9. Persistent WISP sessions.
10. Creation, selection, renaming, and deletion of sessions.
11. One real provider adapter.
12. One mock provider for development and automated tests.
13. Visible provider and model identity where available.
14. Streaming formatted-text responses.
15. Cancellation of an active operation.
16. At most one active operation at a time.
17. Markdown artefacts.
18. Progress artefacts.
19. Notification artefacts.
20. Structured form artefacts.
21. Approval artefacts.
22. A controlled directory-listing tool.
23. A controlled file-read tool.
24. A controlled file-write tool.
25. Approval before file creation, replacement, or modification.
26. Activity entries for provider state, file access, tool use, approvals, warnings, and failures.
27. Local persistence of sessions and preferences outside the selected workspace.
28. Understandable recovery from provider unavailability and missing workspaces.

### 24.2 Recommended R1 capabilities

WISP R1 SHOULD provide:

- recent workspace selection;
- automatic resource-view refresh;
- image preview;
- tabular artefacts;
- safe diagram rendering;
- proposed-file-change preview or diff;
- allow-for-session approval scope;
- export or copy of structured outputs;
- light, dark, and system appearance modes;
- basic usage and timing information when supplied by the provider.

### 24.3 Deferred beyond R1

The following capabilities are explicitly deferred unless an implementation can add them without compromising R1 delivery:

- multiple concurrent agents or operations;
- dynamic third-party UI plug-ins;
- downloadable renderer extensions;
- arbitrary local command execution;
- browser automation;
- remote workspaces;
- collaboration and multi-user sessions;
- native office-document editing;
- full PDF, DOCX, XLSX, or PPTX rendering;
- semantic indexing of the entire workspace;
- Git-specific views and operations;
- persistent workspace-wide permission policies;
- multi-window workflows;
- provider comparison or arena functionality;
- autonomous background operation after the application closes.

---

## 25. Critical acceptance scenarios

The following scenarios are normative examples of the expected behaviour. They do not replace the detailed requirements above.

### AC-001 — Open a workspace

**Given** WISP is running without an active workspace  
**When** the user selects a readable local directory  
**Then** the directory becomes the active workspace  
**And** its immediate contents appear in the Resources panel  
**And** the Resources panel is expanded  
**And** WISP does not modify the selected directory merely by opening it.

Traces to: `WISP-FR-WS-001`, `WISP-FR-WS-002`, `WISP-FR-WS-004`, `WISP-FR-UI-002`.

### AC-002 — Restore an unavailable workspace

**Given** WISP previously used a workspace  
**And** that directory is no longer available  
**When** WISP starts  
**Then** WISP explains that the workspace cannot be restored  
**And** the user can select another workspace  
**And** the application remains usable.

Traces to: `WISP-FR-APP-003`, `WISP-FR-WS-007`.

### AC-003 — Select resources as context

**Given** a workspace is open  
**When** the user selects two files in the Resources panel  
**Then** both files appear as explicit context near the composer  
**And** the user can remove either file before sending  
**And** the submitted message records the remaining selected context.

Traces to: `WISP-FR-CTX-001`, `WISP-FR-CTX-003`, `WISP-FR-CTX-004`, `WISP-FR-CTX-005`.

### AC-004 — Stream an agent response

**Given** a provider is ready  
**And** a workspace and session are active  
**When** the user submits a valid message  
**Then** the operation enters a running state  
**And** supported incremental output appears in the main interaction surface  
**And** the operation ends in a clear completed, cancelled, or failed state.

Traces to: `WISP-FR-CHAT-006`, `WISP-FR-OP-001`, `WISP-FR-OP-002`.

### AC-005 — Cancel an operation

**Given** an agent operation is running  
**When** the user selects Cancel  
**Then** WISP stops further local tool execution for that operation where possible  
**And** marks the local operation as cancelled  
**And** preserves partial visible output as incomplete  
**And** ignores late provider results except for diagnostics.

Traces to: `WISP-FR-OP-004`, `WISP-FR-OP-005`, `WISP-FR-OP-006`, `WISP-FR-CHAT-008`.

### AC-006 — Approve a file write

**Given** an agent requests creation of `reports/summary.md`  
**And** no applicable approval exists  
**When** the request reaches WISP  
**Then** WISP displays an approval artefact in the main interaction surface  
**And** identifies the target path, provider, and requested action  
**And** the file is not created before approval  
**And** choosing Allow once permits only that requested action  
**And** the decision and result appear in Activity.

Traces to: `WISP-SEC-APP-001`, `WISP-SEC-APP-002`, `WISP-SEC-APP-003`, `WISP-SEC-APP-005`, `WISP-SEC-APP-006`, `WISP-SEC-APP-009`.

### AC-007 — Reject a file write

**Given** an agent requests a file modification  
**When** the user selects Reject  
**Then** the file remains unchanged  
**And** the agent operation receives a structured denial  
**And** rejection is shown as a normal operation outcome rather than an application failure.

Traces to: `WISP-SEC-APP-007`, `WISP-FR-ERR-011`.

### AC-008 — Submit a structured form

**Given** the active operation produces a valid form artefact  
**When** the user completes required fields and submits the form  
**Then** WISP validates the values  
**And** returns structured data to the requesting operation  
**And** records a readable representation in the session history.

Traces to: `WISP-FR-ART-FORM-001`, `WISP-FR-ART-FORM-002`, `WISP-FR-ART-FORM-003`, `WISP-FR-ART-FORM-005`.

### AC-009 — Provider unavailable

**Given** a real provider cannot connect  
**When** WISP checks provider status  
**Then** WISP shows the provider as unavailable or in error  
**And** explains whether authentication or connectivity is required  
**And** existing WISP session history remains readable  
**And** the mock provider remains usable when installed.

Traces to: `WISP-FR-PROV-003`, `WISP-FR-APP-001`, `WISP-FR-SES-007`, `WISP-FR-ERR-006`.

### AC-010 — Unsupported resource preview

**Given** the workspace contains a resource WISP cannot render  
**When** the user selects Preview  
**Then** WISP shows the resource path, type, and size when known  
**And** explains that direct preview is unavailable  
**And** states whether the active provider or an available tool can process it.

Traces to: `WISP-FR-RES-010`, `WISP-FR-RES-013`.

### AC-011 — Activity transparency

**Given** an operation reads two files and writes one approved output  
**When** the user expands the Activity panel  
**Then** the panel shows the relevant reads, approval decision, write result, provider, and timing in chronological order  
**And** does not expose secret credentials  
**And** does not claim to show hidden model reasoning.

Traces to: `WISP-FR-ACT-001`, `WISP-FR-ACT-002`, `WISP-FR-ACT-006`, `WISP-FR-ACT-007`.

### AC-012 — Session persistence

**Given** a session contains messages, artefacts, and an approval decision  
**When** WISP is closed normally and reopened  
**Then** the session remains available  
**And** the visible history is restored  
**And** loss of provider continuation state does not erase the WISP-owned record.

Traces to: `WISP-FR-SES-005`, `WISP-FR-PERS-001`, `WISP-FR-PERS-002`, `WISP-FR-PERS-003`, `WISP-FR-PERS-005`.

---

## 26. Requirement priorities

For implementation planning, requirements are classified as follows:

- **R1 mandatory:** explicitly listed in Section 24.1 or required by a critical acceptance scenario.
- **R1 recommended:** explicitly listed in Section 24.2 or marked SHOULD in a directly related R1 capability.
- **Product direction:** broader MUST requirements that define the target product but depend on capabilities deferred from R1.
- **Deferred:** explicitly listed in Section 24.3.

An implementation-specific OpenSpec proposal MUST identify which requirements it delivers, defers, or cannot satisfy. It MUST NOT silently reinterpret deferred functionality as delivered.

---

## 27. Functional conformance

A WISP implementation conforms to this functional definition when:

1. every R1 mandatory capability is present;
2. all critical acceptance scenarios pass;
3. the implementation does not violate a MUST NOT requirement;
4. provider-specific behaviour does not replace the WISP interaction model;
5. consequential local actions remain subject to WISP-controlled policy and approval;
6. the application remains recognisably a lightweight desktop agent workbench rather than an IDE or unrestricted automation shell;
7. documented limitations are explicit and do not contradict user-visible claims.

The implementation MAY differ in internal technology choices, exact persistence representation, and provider integration details, provided those differences remain consistent with this document and `architecture-guidelines.md`. Visual implementation may adapt to native-platform constraints, accessibility, and responsive widths, but MUST remain recognizably aligned with the leading UI mock-up's information architecture, hierarchy, component relationships, and interaction placement.

---

## 28. Summary product statement

WISP is a native, workspace-bound desktop AI workbench for ordinary knowledge workers. It provides a local resource browser, a persistent conversational and interactive surface, controlled agent tools, explicit approval of consequential actions, provider-neutral product behaviour, and an inspectable activity history.

The user remains in control of the workspace and local actions. The provider supplies intelligence; WISP supplies the trusted desktop environment in which that intelligence can act.
