# I017 — Execute an edited CBPF source buffer from the desktop UI

## Goal

Make the first real CAD path usable from the Remote window. Keep the existing worker, transport and CBPF adapter; do not make a second execution mechanism.

## Design

- Organize GUI into gui/mod.rs (window), view.rs (connection/result view), editor/mod.rs (source buffer and file actions), smoke.rs and tests.rs. No new third-party dependencies.
- Editor contains explicit CPython and CBPF checkout paths, source filename and multiline source text. New/Open/Save and explicit discard protect unsaved edits; no silent replacement. Run submits the current immutable text snapshot, not a file re-read. CLI still accepts a file. Shared bounded file reading in model_run/input.rs.
- Run only while connected, no concurrent command. Show actual target, body identities and elapsed time. Model execution remains on the existing worker, never in the GUI frame. Local file actions are synchronous and small; no dialog or project import support yet. Keep old diagnostic box action during regression.
- Actual GUI smoke takes explicit configuration and qualified example path. Opens the file, edits the in-memory Box length from 60 to 45 without saving, connects and invokes the ordinary Run action. On success emits the observed result and closes. No test-only model creation path.
- Existing GUI smoke remains. When both gui and control are selected, reuse one GUI preparation (Windows Mesa copy or Linux software GL) and one pinned CBPF checkout; run the GUI model smoke against the actual existing test desktop. Control-only still runs CLI model verification without GUI preparation. GUI production source changes select both gui and control; no unrelated CBPF-only checks unless required by source or shared configuration.
- Independent reference client proves bbox [-22.5,-20,20] to [22.5,20,30], 18000 mm³, one closed body, actual body identity, unsaved input file unchanged, all previous documents preserved and new unsaved active tab. Both platforms. Unit tests check dirty protection, source snapshot, input validation, run disabled without connection and existing worker state.
- Trusted pilot remains limited to new solid.box and current fixture quotas. No multi-tab, syntax highlighting dependency, parameters, package distribution or sandbox claim.

I016b PR 48322701242 passed actual 60×40×10 CAD on Linux and Windows; integrate I017 only after its DEV result passes.

## First qualification correction

Linux run 48324451667 built and passed 28 app unit tests, existing CLI/GUI and actual CBPF CLI geometry. The actual GUI command exited successfully, but the independent verifier rejected extra JSON output. Window close is asynchronous, so the smoke state could emit the same result on another frame. Mark completion and ignore subsequent smoke frames; retain strict single-object parsing and capture redacted stdout/stderr evidence. Requalify both platforms. No geometry assertion removed.
