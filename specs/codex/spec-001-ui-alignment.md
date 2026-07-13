# SPEC-001: WISP UI alignment

Status: Proposed

Owner: Codex implementation

Leading reference: [`images/ui-mockup.png`](../../images/ui-mockup.png)

## Conclusion

The current `wisp-codex` desktop UI implements much of the required application
plumbing, but it does not yet express the product shown by the leading mock-up.
It presents a stock-widget engineering surface where the product requires a
cohesive knowledge-worker workbench. Alignment is not a theme-only exercise: it
requires changes to the UI projection, resource-tree state, operation timeline,
component library, mock-provider showcase flow, and visual system.

The mock-up leads for information architecture, visual hierarchy, density,
component grouping, and action placement. Exact pixels may adapt to native egui
rendering, accessibility, platform chrome, and responsive widths. Security and R1
capability constraints continue to take precedence; for example, the mock-up's
historical “Created folder” entry does not authorize an unrestricted directory-
creation tool.

## Goals

1. Make the default desktop workbench recognizably match the mock-up.
2. Preserve one ordered central timeline across messages, progress, artefacts,
   interactions, approvals, errors, and resolved outcomes.
3. Replace flat directory navigation with a real incremental resource tree.
4. Establish a centralized native-egui design system and reusable components.
5. Support System, Light, and Dark appearance modes through one simple, stylish
   top-bar control.
6. Provide a deterministic offline showcase that renders the reference state.
7. Preserve WISP's provider-neutral, non-executable, approval-controlled security
   model.

## Non-goals

- Pixel-identical reproduction across operating systems.
- Browser, webview, HTML, CSS, JavaScript, or provider-supplied native UI.
- Adding create, move, delete, process, or generic network tools merely because an
  example appears in the mock-up.
- Changing workspace containment, approval integrity, persistence ownership, or
  provider security policy.

## Required alignment

### UI-ALIGN-001 — Unified operation timeline

Introduce a provider-neutral `TimelineItemView` projection with stable ordering and
variants for user/assistant messages, streaming output, progress, artefacts, forms,
approvals, resolved outcomes, notifications, and errors. The central renderer MUST
make one ordered pass over this projection. Items correlate to session and operation
IDs, and updates replace the same stable item instead of moving it.

Resolved approvals and forms remain as inert history cards. Session replay restores
the same order; no item type is appended later merely because it uses a different
collection or persistence file.

### UI-ALIGN-002 — Compact top bar

Recompose the top bar into three visual zones:

- leading: WISP brand and active workspace selector;
- center: active session title and session menu;
- trailing: provider status, provider selector, model selector, Activity toggle,
  appearance control, and settings.

Secondary actions such as new/rename/delete session, recent workspaces, close
workspace, and panel management belong in menus or popovers. At the reference
desktop width, the top bar MUST remain one row. Provider status uses ordinary
language and a semantic indicator rather than a debug enum string.

### UI-ALIGN-003 — One appearance control, three modes

The top bar contains one compact appearance button. It displays a restrained icon
for the active preference/effective appearance and opens a small three-item popover:

- System
- Light
- Dark

The persisted value is the preference, not merely the currently resolved palette.
System follows the operating-system theme when available and updates live when egui
reports a change. If the platform preference is unavailable, System falls back to a
documented default without changing the stored preference.

All three modes use centralized design tokens. Ordinary widgets MUST NOT hard-code
semantic colours.

### UI-ALIGN-004 — Hierarchical Resources surface

Model expanded directories explicitly and retain visible ancestors while loading
children lazily. Render directories and files with consistent native icons,
indentation, disclosure controls, selection/focus states, and context indicators.
Filtering retains workspace-relative paths and presents understandable matches.

The panel includes:

- compact Resources header actions;
- search/filter control;
- incremental tree;
- selected resource state;
- a bounded preview card with filename, type, size, Preview/Details affordances;
- workspace refresh/synchronization status.

Adding context SHOULD be a contextual row action or selection affordance, not a
repeated full-text button on every row.

### UI-ALIGN-005 — Conversation and artefact composition

Render conversation turns without a generic boxed group around every message.
Distinguish You and WISP using restrained avatars/brand marks, typography, and
spacing. Streaming state remains visible without exposing operation UUIDs in the
ordinary interface.

Provide purpose-built native cards for:

- multi-stage plan/progress status;
- proposed structured content or outline;
- forms with labels above controls and responsive column layout;
- file proposals with target, type/size where known, digest/base identity, and diff;
- approvals with action icon, target, reason, provider, scope badge, and clear
  decision hierarchy;
- resolved approvals/interactions and recoverable errors.

The Markdown renderer MUST visibly preserve headings, paragraphs, ordered and
unordered lists, emphasis, inline code, fenced code, links, and basic tables.

### UI-ALIGN-006 — Composer

Build the composer as one bounded bottom surface within the central region.
Selected context occupies a distinct row containing a count, Clear action, and
chips with file name, parent path, resource icon, and individual remove control.

The entry row contains the multiline editor, context/attachment affordance where
supported, keyboard hint, Cancel while active, and a trailing primary Send action.
Send remains disabled for invalid empty input and never becomes an ambiguous default
for approvals or forms.

### UI-ALIGN-007 — Semantic Activity timeline

Render Activity as compact semantic rows using category/status icons, plain-language
summary, target or secondary detail, timestamp, and progress/pending emphasis.
Group entries into useful time sections such as Today and Earlier while preserving
exact order. Provide a panel-collapse action and a path to the complete log.

Raw enum names, correlation IDs, and JSON details appear only in expandable
diagnostics. Security-relevant reads, disclosures, approvals, and writes remain
visually distinguishable without relying on colour alone.

### UI-ALIGN-008 — Central design system

Create a UI theme/component layer defining:

- System/Light/Dark resolution;
- typography roles;
- spacing scale;
- panel and card surfaces;
- borders, rounding, and restrained elevation;
- primary, neutral, selected, focus, success, warning, error, and pending tokens;
- icon sizing and button hierarchy;
- reusable card, chip, status, toolbar, empty-state, and diagnostic components.

Light mode follows the mock-up's restrained neutral surfaces and blue primary
accent. Dark mode preserves hierarchy and contrast rather than mechanically
inverting colours. System resolves to one of these token sets.

### UI-ALIGN-009 — Deterministic reference scenario

Extend the offline mock provider with one composite `UiAlignmentShowcase` scenario
that emits a deterministic sequence corresponding to the mock-up: user request,
streaming WISP response, progress updates, structured outline, optional form, exact
file proposal, pending approval, and correlated Activity entries. It MUST require no
network or credentials and MUST not mutate a workspace before approval.

### UI-ALIGN-010 — Responsive and accessible behavior

At reduced width, collapse Activity first, then allow Resources to collapse while
retaining top-bar access, pending actions, and the composer. Long labels truncate
with accessible details rather than forcing routine header wrapping.

All primary interactions remain keyboard reachable with visible focus. Status,
selection, success, warning, error, and approval state use text or icons in addition
to colour. System, Light, and Dark modes meet the same readability requirements.

## Implementation sequence

1. Add `TimelineItemView`, stable ordering, persistence replay, and in-place outcome
   transitions.
2. Add hierarchical resource-tree projection and expanded-node state.
3. Introduce centralized design tokens, icon assets, and reusable native components.
4. Rebuild the top bar and three-mode appearance control.
5. Rebuild central history, artefact cards, forms, approvals, and Markdown rendering.
6. Rebuild Resources, Composer, and Activity around the new components.
7. Add the deterministic alignment showcase and visual regression fixtures.
8. Validate responsive widths, keyboard navigation, all appearance modes, and
   platform rendering.

## Acceptance criteria

- At the reference desktop size, the rendered workbench is recognizably aligned with
  the mock-up without a second routine top-bar row.
- Resources is a true expandable hierarchy and preview remains available.
- Central items appear in exact event order and resolved requests remain in history.
- The reference composite operation can be demonstrated entirely offline.
- Selected-resource chips can be removed individually or cleared together within
  the composer.
- Approvals clearly prioritize Allow once, scoped Allow for session, and Reject
  without weakening fingerprint or atomic-write guarantees.
- Activity uses semantic rows and reserves raw JSON for diagnostics.
- One top-bar control selects System, Light, or Dark and persists the preference.
- System, Light, and Dark pass visual, contrast, keyboard-focus, and responsive tests.
- No browser runtime, executable provider UI, ambient tool, or unapproved mutation is
  introduced.

## Verification

- Reducer tests for mixed timeline ordering, updates, replay, and resolved outcomes.
- Resource-tree tests for incremental expansion, filtering, selection, and external
  invalidation.
- Component tests for cards, chips, appearance resolution, focus, and semantic state.
- Snapshot or screenshot comparison at reference, medium, and minimum widths in
  System, Light, and Dark modes.
- Offline end-to-end showcase test including approval rejection and acceptance.
- Existing workspace containment, approval integrity, redaction, persistence,
  package, and OpenSpec checks remain mandatory.
