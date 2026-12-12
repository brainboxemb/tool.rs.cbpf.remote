# I017 — Execute an edited model from the GUI

## 1. Purpose

Make the real model execution path usable from the Remote window.

## 2. Change and requirements

Separate window management, presentation, editor state, file actions and automated smoke tests. Keep the existing execution and connection services.

New/Open/Save protect unsaved changes. Run captures the current text rather than re-reading the file. The interface remains responsive, rejects concurrent commands and displays the actual target, bodies and elapsed time.

The first pilot used one editor buffer and explicit CPython/checkout settings. Those settings are superseded by I023; they are not current product requirements.

## 3. Acceptance criteria

- Unit tests cover unsaved text, input validation, run snapshot and the connection requirement.
- Actual GUI smoke opens the pinned Box, changes length from 60 to 45 without saving, and invokes the ordinary Run action.
- Independent CAD measurements confirm bounds [-22.5,-20,20]–[22.5,20,30] mm, volume 18,000 mm³ and one closed body. The source file and earlier documents remain unchanged.
- Qualify the actual editor and real CAD path on Linux and Windows; retain existing GUI and CLI regression checks.

## 4. Status and verification history

Historical single-buffer editor. A duplicate smoke output defect was corrected without relaxing JSON parsing. See [I017-01](../reports/I017-01.md). Multi-tab editing is separate.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0017-editor.md).
