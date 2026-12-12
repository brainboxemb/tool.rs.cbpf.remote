# I037 — Compare and accept Assistant source proposal (#123)

## Goal

Apply a deliberately accepted I036 source replacement to the active editor as an unsaved edit. The review must identify the exact original and proposed text; no save, syntax execution, parameter Apply, CAD Run or document creation follows acceptance. I036 must pass both platforms before this feature integrates.

## Existing work

The pinned previous Remote (6a236ac32bbc6cfce22b17c67fce7bf1191732b3) implements the review window and one-shot owner dispatch in `src/incoming_mcp_ui.rs` and `src/mcp_proposal.rs`. Its `src/source_ui.rs` records before/after source and selections in egui's existing undoer for programmatic source edits. Reuse those patterns, not its MCP server, grants, Runtime or workspace graph.

Current Remote's `View::can_edit` guards modal dialogs, pending CAD actions, project work and unapplied parameter drafts. `Editor::matches_run` checks exact tab ID, path and text; `Editor::widget_id` identifies the existing text edit state. I036 retains one pending complete replacement with its original source capture and correlated completed turn.

## Proposed behavior

1. Keep the exact original and proposed source review. Display a conservative line-change range: identical complete-line prefix and suffix, then old/new changed middle. This is not a minimal diff. Do not normalize whitespace or line endings. Count using existing source strings, no external diff dependency or quadratic comparison.
2. Show **Apply to editor (without save or run)** only when the pending review matches the active captured source and ordinary workbench editing is available. If the editor contains unsaved text, explicitly say that applying replaces it. The user must choose the action; no automatic proposal application or shortcut that bypasses review.
3. The review returns a local approval identity to View. The Assistant receives no mutable editor or CAD client. After source-tab interaction, View rechecks the existing edit guard and calls the local proposal owner to obtain the exact replacement only for the current pending identity, active source and retained normal completion. Consume the approved candidate once; a stale, blocked or wrong identity never applies. No fallback to another tab.
4. The editor changes only its active buffer. Preserve tab ID, path, saved baseline, other tabs and run history. Use the existing egui undoer to record before/after source and valid character selection; do not introduce a separate undo stack. If the editor state is not available, refuse rather than claim undo support. Request focus on the active source after successful edit. Leave the buffer dirty relative to its saved baseline; unchanged source remains unchanged.
5. The user may undo/redo, save or explicitly Run through existing actions. Source is still untrusted text; applying does not claim that it is syntactically valid or that geometry was created. No external process, filesystem or CAD authority is added.

## Verification specification

| ID | Input / precondition | Expected observation |
| --- | --- | --- |
| V01 | Original/replacement identical, insertion, deletion, replacement; Unicode, CRLF, repeated and empty lines | Exact changed-range partition reconstructs both texts; no normalization. |
| V02 | Completed source-bound proposal, active matching tab, explicit Apply | Exact replacement in same in-memory buffer; other tab, saved file, CAD trace and document inventory unchanged. |
| V03 | Unsaved original; accepted edit; Undo/Redo through existing editor | Undo restores original exact text and dirty state; Redo restores replacement. |
| V04 | Wrong or replayed approval identity, no candidate, stale source, save-as, switch/close | Refused; no buffer mutation or implicit fallback. |
| V05 | Pending parameter draft, CAD operation, project task or modal close prompt | Apply unavailable; owner rechecks guard even if action is invoked directly. |
| V06 | Context prompt stopped locally, agent replies end_turn | Exact correlated completion records local cancellation; no source proposal eligible. |
| V07 | Explicit Apply, then no Run/Save | No CAD action, document creation or disk write; normal independent Run/Save still available. |

Use the deterministic ACP peer and actual workbench plus existing headless egui editor input tests. Manual configured provider and physical GUI acceptance remain separate. No new dependency or protocol.

## Status

Historical design checkpoint. See implementation and qualification below.

## Implementation checkpoint

I036 PR #122 passed both platforms and is integrated at 17dba65ba74cac3c12c53959dc392ba595e511d5. Permanent DEV is tracked independently. The independent I037 Linux helper run 48585331793 failed to compile its test because egui 0.37 RawInput no longer has a top-level modifiers field. Keep modifiers on the actual Key event; do not remove the Undo/Redo assertion. The owner uses a monotonically increasing local approval ID and removes the consumed source binding before dispatch. If the editor refuses the synchronous replacement (for example no text-edit state), report failure and require a new proposal; no silent overwrite or reuse. The review emits an ID only, and View rechecks can_edit after rendering source/project interactions. The deterministic peer adds a context turn cancelled locally with a correlated end_turn response; no proposal may be selected from it.

## Integration

PR #124 and permanent DEV passed both platforms; merged as 299059517f9e5c61f296531a6d15e5ad954f7105. See [I037-01](../reports/I037-01.md) and [I037-02](../reports/I037-02.md). Ordinary explicit Run/Save remain separate; I038 extends the integrated workflow evidence. Actual configured provider and physical interaction remain manual.
