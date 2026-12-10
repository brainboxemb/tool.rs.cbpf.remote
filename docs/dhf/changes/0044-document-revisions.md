# I044 — Shared document state and non-replayable source revisions (#137)

## Goal

Move the current document state owner out of the GUI module and strengthen revision identity before exposing a document interface to agents (I043). Keep one owner of source tabs, text, saved baseline and captures. This is a prerequisite, not a sandbox or permission implementation.

## Change and requirements

- Move the existing source-tab state and tests into an application document module. The GUI renders that owner and invokes its edit operations; do not copy source state or introduce a second document service.
- Capture the monotonic revision of each tab in addition to the existing tab identity, path and exact text. Invalidate previous captures after a source edit, Undo/Redo, changed path/identity, discard that changes text, or reuse of the initial blank tab on open. Do not reset the revision on save or restore earlier text. Unchanged text assignment, selection and same-path save without identity change do not advance it. Exhaustion must deny capture matching and Run rather than wrap.
- Keep the existing capture and match methods as the common source binding for Run, Apply, history and Assistant proposals. A change followed by restoration of the same text must not make an older authorization or result current again. This deliberately makes older results stale even when the editor text is restored. Retained results remain readable.
- Keep existing file I/O, source size limit and editor Undo/Redo. The GUI reports actual TextEdit changes to the document owner; do not clone the full text on every frame.
- No new execution authority, sandbox, provenance policy, provider access, runtime dependency or CAD operation. Until subsequent verified isolation/admission changes, existing trusted native operation is not a security sandbox.

## Verification specification

| ID | Input / method | Expected result |
| --- | --- | --- |
| V01 | Existing independent tab, file collision, save/close/discard and Run snapshot unit tests | Existing behavior and exact captured text preserved. |
| V02 | Capture, change text, restore same text, compare; assign unchanged text | Old capture stays stale; new capture matches; no-op does not invalidate. |
| V03 | Capture before path change, save as and restore path; open into pristine initial tab | Old capture cannot become current; same-path save with unchanged identity stays current. |
| V04 | Select different tab, edit it and reselect first | First revision unchanged; captures for different tab denied. |
| V05 | Headless actual egui proposal replacement and Undo/Redo | All actual source changes advance revision, stale captured source does not become valid; existing Undo/Redo and saved-file preservation still pass. |
| V06 | Exhausted revision | Matching and Run capture denied; no wrap. |
| V07 | Existing GUI, Assistant, parameter Apply, history and actual SolidCraft verification | Linux and Windows qualification against real executable; independent geometry and previous document preservation unchanged. |

Use the existing test and verification tasks. No new framework. Record build and test durations from exact CI evidence. Native-source provenance and enforceable sandbox/session grants are independent follow-up gates and must precede any autonomous agent execution.

## Status

Design recorded before implementation. Integration pending.
