# I035 — Explicit Assistant model context (#119)

## Goal

Let a user ask the connected Assistant about the current CBPF model using the exact unsaved editor text and selected entries from the version-matched API reference. Ordinary chat must continue to work without sending either. This proposal depends on I034 (#117 / PR #118); it does not approve broader access or source authoring.

## Existing implementation

- The previous Remote at `6a236ac32bbc6cfce22b17c67fce7bf1191732b3`, `src/assistant.rs` and `src/assistant/wire.rs`, has explicit attachments and a capability-dependent initial context. Retain the explicit user action, not the file/folder attachment or initial system-prompt mechanism. A path attachment is not an immutable snapshot of unsaved text.
- The current editor exposes `active_id`, `tab_details`, `capture_run` and `matches_run` in `src/gui/editor/state.rs`. Its tab ID is stable and its Run capture binds exact path and text. Reuse this identity and comparison behavior without requiring a valid or runnable model: the Assistant must also help with incomplete source.
- I033 `src/reference/mod.rs` exposes the verified `Catalog::load`, `search`, `detail` and `revision`. Use the same catalog; no separately generated reference or network lookup.
- I034 `Session::prompt` constructs one ACP text block. It limits text to 16 KiB; the transport limits the complete serialized request to 32 KiB. It currently changes phase before transport validation. Check the actual serialized size before changing session phase in this slice. Keep request IDs and session IDs inside the connection worker.

## Proposed user flow

1. Open Assistant and connect as in I034.
2. Enter a question. Optional actions capture the selected editor buffer and select API entries. Display the exact captured text and reference entries before Send.
3. Show the selected tab identity locally, whether the text is unsaved, and the CBPF source revision. Show the amount of context being sent.
4. Send only after explicit user action. Clear the selected context after an accepted submission. Keep it when submission is rejected so the user can remove entries or recapture.
5. The response is chat text only. No source modification, save, CAD execution or automatic second request.

If context is not selected, the existing chat-only request is unchanged. Before sending, compare the selected tab ID, path and text against the capture. If they differ, reject the context and allow recapture or removal. Closing the tab invalidates the selection. Switching away and back to the same unchanged tab is allowed because identity and text are identical at submission; this is a snapshot comparison, not a monotonically increasing editor revision. Path comparison stays local. Do not send absolute paths, other editor tabs, run history, CAD state, environment variables or credentials automatically.

## Implementation proposal

| Responsibility | Proposed behavior |
| --- | --- |
| Workbench | Capture and validate the immutable source selection against the active editor. No filesystem reads. |
| Reference selection | Resolve selected entry IDs from the existing verified catalog. Preview the actual selected entry text and revision. If unavailable, disable that selection and explain why. |
| Assistant composer | Combine the question and explicitly selected data in a clearly identified text representation. Use an unambiguous encoding for source and reference text; do not treat it as hidden system instructions. Preview exactly what is sent. |
| ACP session | Construct the complete request with the current session ID and next request ID. Validate the text and serialized frame before clearing prior events or advancing state. Refuse oversize input without disconnecting a healthy session. |
| Transport | Keep I034 quotas, deadlines and process ownership unchanged. No new dependency or protocol. |

Use the same bounded message representation already present in I034. The precise content format and UI controls are review items. No silent truncation, automatic selection of reference entries, new persistent grant, MCP server, file access or CAD handle. The external agent retains its ordinary OS permissions; this is not a sandbox. The user must review any sensitive text before sending it.

## Verification specification

Use a deterministic ACP peer and the existing Linux and Windows build/verification modules. The peer must independently inspect the exact received JSON. The native GUI check must exercise the workbench state transitions; manual mouse interaction and an actual configured provider remain separate acceptance.

| ID | Input / precondition | Expected result and method |
| --- | --- | --- |
| V01 | Connected, no context selected, ordinary question | Peer receives the unchanged I034 text-only prompt; no extra message. |
| V02 | Unsaved editor text differs from saved file; explicit capture and Send | Peer sees exactly captured unsaved text and question, once. Saved file is byte-identical. |
| V03 | Capture incomplete Python source | Preview and send are available; no syntax validation or execution. |
| V04 | Edit, rename, close or switch tab after capture | Stale selection rejected before ACP send. Peer receives no prompt; recapture or remove context. |
| V05 | Switch away and back, same tab/path/text | Original capture remains valid; exact text is sent. |
| V06 | Select API entries from verified I033 catalog | Peer sees only selected entries with correct source revision. Compare against the embedded catalog. |
| V07 | Unavailable or mismatched catalog identity | Reference context unavailable with explicit message; chat and source-only context still work. |
| V08 | Source containing newlines, quotes, delimiters and non-ASCII text | Exact decoded source matches capture; no ambiguity or accidental truncation. |
| V09 | Combined text at and beyond the existing text limit; escaped input near frame limit | Valid request sent; invalid request rejected locally before phase change or network/pipe write. Previous turn and session remain usable. |
| V10 | Rejected submission followed by corrected input | Selection retained on rejection; accepted submission clears only the submitted selection. |
| V11 | Connect, context selection, send, cancel and disconnect | Existing process cleanup and cancellation remain valid. No stale selection on new connection. |
| V12 | Every context scenario | Editor text, saved file, CAD trace and document ownership unchanged. No unsupported ACP permissions granted. |

Record the actual fixture results and the exact binary identity in the executable-specific report. Run the existing full affected qualification on both platforms before integration.

## Open design items

Review the context preview layout, exact text encoding, API entry detail fields and local path comparison semantics. The 16 KiB text limit is intentionally unchanged in this proposal; large models may not fit. Do not increase message or history limits without measured requirements. Source proposals, diff review and execution are separate changes.

## Status

Initial design checkpoint (historical). Implementation and qualification are recorded below and in the integration report.

## First implementation checkpoint

I034 is integrated at e3eb5a71c49302b017524bca03184668b6576158; permanent DEV qualification is tracked independently. Implement V09 first: share the existing 32 KiB request bound between Session and transport, construct the exact request with its next ID and session before mutating phase or prior events, and return a clear local error on overflow. Keep the existing 16 KiB UTF-8 prompt limit and framing. Add tests for escaped text exceeding the frame bound, exact-boundary acceptance, previous reply preservation and successful recovery without reconnecting. This is a prerequisite for the model-context composer, not the full feature. No new dependency or context encoding is introduced at this checkpoint.

## Context composer implementation choice

Reuse the existing editor RunSource capture and comparison; split the capture from run validation so incomplete Python remains available for a question. Keep the capture's tab ID, path and text in the workbench only. The Assistant receives a read-only editor reference during drawing, never a mutable editor or CAD client in the connection worker.

Use the existing API browser to add the selected entry to the Assistant draft. No second catalog or search UI. The selected entry is resolved from the verified embedded catalog. Include its ID, name, syntax, summary and existing public documentation fields (description, parameters, return information, usage, examples or geometry fields/members/values), excluding implementation and qualification evidence. The exact revision accompanies selected entries. The user can remove any entry.

Keep one ACP text block. With no context, preserve the question exactly. With context, encode a text prefix `CBPF context (JSON):\n` followed by a JSON object with `question`, optional `source` (exact text), and optional `cbpf_reference` (revision and selected entries). JSON string encoding keeps delimiters and incomplete source unambiguous. No local paths, tab IDs or implicit data are encoded. The composer displays the exact composed text before Send and reports the UTF-8 byte count. The worker checks the actual serialized request before sending. Keep the same bounded prompt and frame sizes. Reject additions that would exceed the text bound; do not truncate. Disable changes while a prompt is pending; clear the draft only on accepted submission, explicit removal, panel close or new connection.

The next checkpoint adds the independently testable draft and reference selection. Native GUI and peer tests must follow before I035 is accepted.

The size preview uses the empty next ACP request length supplied by the session worker, plus the exact JSON string encoding length of the composed text. The worker repeats its request-size check before committing any session state. The browser's public example fields (name, description, code) are included; expected-result and source-file metadata are excluded. The deterministic peer checks the complete selected payload against independently projected fields from the actual embedded catalog and the unsaved source; plain chat and the previous cancellation sequence remain unchanged.

## Windows qualification correction

Run 48577598321 passed Linux. Windows passed the main application tests (93/93), CAD control, build and package tests, but the synthetic peer rejected the context after the Rust GUI preview had matched the independently generated expected JSON. The fixture used Python text-mode stdin with an implicit platform encoding, which can misdecode UTF-8 on Windows. Use explicit UTF-8 binary pipe framing for fixture input and output, preserving the existing product protocol and exact comparison. Detect a synthetic peer failure promptly rather than waiting for the GUI deadline. Repeat full qualification on both platforms before merge; the root cause remains provisional until the new run passes.

## Integration

PR #120 and permanent DEV qualified on Linux and Windows; merged as 2fcc4222f734c825bd91718ef1316af6da4ac008. See [I035-01](../reports/I035-01.md) and [I035-02](../reports/I035-02.md). Real provider acceptance remains manual; proposal selection and source application are separate changes.
