# I028 — Restore the workbench (#80)

## 1. Purpose

Restore the recognizable editor-first workbench. Problems, Output and Communication are part of the layout and must display actual information from the first implementation.

## 2. Change and requirements

Use the previous [workbench implementation](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/src/workbench_ui.rs) as the reference. Retain the current egui editor, file actions and I026 single executable.

```text
File | Edit | View | Tools | Help
New  Open  Save  Save As | Connect  Disconnect  Run
+------------------------------------------------+
| Source tabs                                    |
| Python editor                                  |
+------------------------------------------------+
| Problems | Output | Communication       Collapse |
| Selected diagnostics                            |
+------------------------------------------------+
| Connection status | Problems | Version         |
```

The dock can resize, collapse and expand. The status strip remains available when the dock is collapsed. Offer light and dark themes. The maintainer additionally requires working clipboard operations (10 December 2026): enable eframe's supported system clipboard feature, use its existing Cut/Copy/Paste commands and keyboard shortcuts, and preserve the selected editor's identity. Do not introduce a second clipboard implementation. Do not show controls for unimplemented Explorer, parameters, run history or Assistant.

Problems displays real file, connection and execution errors with action and source context where available. Do not claim syntax or semantic validation when none has been performed. Output shows submitted actions, outcomes, measurements and bounded interpreter diagnostics. Communication shows actual exchange metadata from the control connection: request ID, method or fixed command name, outcome and elapsed time. Do not capture authentication tokens, arguments, full replies or source. Retain a bounded session log and allow clearing and copying its displayed contents. Trace collection must not alter connection semantics or block the window.

## 3. Acceptance criteria

- Copy, cut and paste text through the operating system clipboard, including text from another application. Preserve multiline Python and Unicode text. Verify the actual Windows clipboard independently, not only egui's simulated clipboard. Test menu actions and record which shortcut/OS interactions remain manual.
- Existing file and editor behavior remains unchanged; the actual window opens on Linux and Windows.
- Select each diagnostics tab and exercise collapse/expand, theme and status controls. Confirm diagnostics reflect observed actions, not fabricated validation.
- Actual connection and model tests record the matching request IDs, outcomes and CAD measurements. Refusal and failed transport remain distinguishable; no authentication token or raw payload is retained by the trace.
- A failed action appears in Problems; a successful model appears in Output with its originating source. Changing the selected source must not relabel an earlier result.
- Keep the trace and displayed logs bounded. Preserve previous CAD documents and unsaved source.
- Run the full I026 acceptance suite, record I028-specific observations in the executable report, and deliver one EXE inside the ZIP only after successful qualification.
- Measure incremental GUI rebuild and relink separately from cold build.

## 4. Status and verification history

Requested on 10 December 2026. Project Explorer, parameters, run history and Assistant remain later changes. Manual comparison with the previous workbench remains separate from automated smoke.
