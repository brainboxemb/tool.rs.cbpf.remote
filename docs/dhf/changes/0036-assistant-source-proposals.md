# I036 — Revision-bound Assistant source proposals (#121)

## Goal

Let the user select a complete Python source proposal from a finished Assistant reply for local review. A proposal does not change the editor, save a file, or run CAD. I035 explicit context must qualify before this feature integrates. Reviewing and accepting a replacement into the editor are separate from selecting it.

## Reference

The pinned previous Remote (6a236ac32bbc6cfce22b17c67fce7bf1191732b3), `src/mcp_proposal.rs`, separates proposal submission, review and approval, binds the proposal to the exact source revision and rejects a second pending proposal. Reuse these ownership rules, not the previous MCP server, grants, Runtime or workspace graph.

Current Remote retains up to eight turns in `src/assistant/connection.rs`. `Session` correlates ACP replies, but currently emits the same Ended event for a cancelled and a normally completed turn. `src/gui/assistant/transcript.rs` already presents fenced code; it is not a source parser. I035 captures editor tab ID, path and exact text locally. `Editor::matches_run` checks the same active source; `View::can_edit` governs actual edits in the workbench.

## Scope and implementation

1. Preserve the existing local command ID in each accepted prompt's Turn. Retain the correlated stop reason in Session/Turn. Only a normally completed reply (end_turn) to a prompt that was not locally cancelled is eligible. A refusal, failure, cancelled, max_tokens or other stop reason cannot be selected as a replacement. A stop reply must match the pending JSON-RPC request; do not infer completion from phase Ready or the Ended event. No protocol change.
2. On accepted context submission, move the exact source capture to local GUI metadata keyed by the acknowledged command ID, not text, list position or agent-supplied identity. Prune metadata when the corresponding turn leaves the existing eight-turn history. No source binding for ordinary or reference-only chat. Clear metadata on reconnect and panel close.
3. Reuse the transcript's code-block rendering. Show a deliberate Review source action only for a complete Python fenced block in an eligible turn with a matching source capture. Unknown languages, incomplete fences, and plain chat do not produce proposals. The user chooses which block; no automatic selection or execution. Treat all output as untrusted text.
4. Store one pending local proposal with the original capture, turn ID and complete replacement. Refuse a second while one is pending; Dismiss is explicit. Check that the source still matches and the turn remains retained, including when displaying the candidate. A stale selection must never silently become a proposal against a different model. Use existing source and message limits; reject rather than truncate. No file read, write, CAD operation or persistent grant.
5. Present a local read-only review of the original and proposed text; no Apply button in this slice. I037 will define and qualify the separate comparison/acceptance action using existing editor guards, including unsaved edits and pending parameters. Run remains explicit.

The complete replacement interpretation and exact review layout are proposed implementation choices. The first independent checkpoint only implements local turn ID and correlated completion metadata, which does not depend on I035's UI. Do not merge this change before I035 passes both platforms. No new dependency or protocol.

## Verification specification

| ID | Input / precondition | Expected observation |
| --- | --- | --- |
| V01 | Normal correlated end_turn | Exact local accepted prompt ID, normally completed metadata. |
| V02 | Cancel followed by cancelled or end_turn reply | Never eligible; late text remains ignored. |
| V03 | Other stop reason, failed connection, incomplete reply or rejected prompt | No eligible completed turn; previous accepted turn is preserved on local refusal. |
| V04 | Two context prompts with identical question and different source captures | Each binds to its own acknowledged ID; no inference from text. |
| V05 | Chat-only or reference-only prompt | No source proposal action. |
| V06 | Two complete Python blocks; incomplete/other language block | Only explicitly selected complete Python block can become candidate. |
| V07 | Edit, save-as, switch or close tab | Source comparison rejects candidate; no fallback to another tab. |
| V08 | Eight-turn retention, reconnect, close panel | Evicted or old-session turn cannot produce candidate. |
| V09 | Pending proposal and second selection | First remains unchanged until explicitly dismissed. |
| V10 | Replacement too large, empty, NUL or malformed fence | Refused locally; no truncation. |
| V11 | Valid candidate displayed, then dismissed | Original editor and saved file byte-identical; CAD trace and document ownership unchanged. |

Use the existing deterministic peer and native workbench checks on Linux and Windows; no real-provider claims from fixture tests. No new MCP server, authoring endpoint, dependency or automatic CAD execution.

## Status

Historical design checkpoint. The implementation and qualification are recorded below.

## Implemented review choices

Reuse a single parser for rendering and selection. Backtick fences on their own lines are recognized; only a closed fence explicitly labelled python or py (case-insensitive, no extra attributes) can be selected. Exact byte slices preserve indentation and line endings. Unclosed fences still render but are not candidates. The complete proposed source must be nonempty and pass the existing source size/NUL checks; no syntax execution is implied.

The local accepted command ID and correlated stop reason are retained with each turn. The workbench moves the accepted source capture into a map pruned against the existing eight-turn history. The selection rechecks the exact retained turn, normal completion and source match. The read-only review uses the same source capture. Changed source marks a pending review as stale; only a return to the exact captured tab/path/text makes it current again. No Apply in I036. Explicit disconnect, panel close, new connection or loss of the active connection clears proposal metadata. This uses the existing snapshot comparison semantics, not a monotonically increasing revision.

Native workbench smoke selects one of two Python blocks, refuses another until dismissal, checks stale source and alternate selection, and independently verifies source file bytes and unchanged CAD trace. Unit tests cover correlated cancellation, exact ID, other/incomplete fences and eviction. UI-012 is an additional executable-specific acceptance case.

## Integration

PR #122 passed Linux and Windows and was squash merged at 17dba65ba74cac3c12c53959dc392ba595e511d5. See [I036-01](../reports/I036-01.md). Permanent DEV is tracked separately. I037 adds a separate local acceptance action; I036 itself has no editor mutation authority.
