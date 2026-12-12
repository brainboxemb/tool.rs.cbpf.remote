# I021 — Repair the desktop workbench (#62)

## 1. Purpose

Restore basic Windows editor usability after manual feedback about a console window, duplicate scroll-area ID and failing Open action.

## 2. Change and requirements

Use the previous Remote interface as a usability reference, not as an execution or runtime dependency.

- The editor occupies the main area. File actions are accessible from the menu and toolbar; connection settings and model output have distinct areas.
- Windows must use the GUI subsystem without opening a console. Give each scroll area a unique identity.
- Use native Windows Open and Save As dialogs. Cancel must leave the current document unchanged. Failed file operations must preserve the editor state.
- Protect unsaved edits, implement ordinary keyboard shortcuts and check unsaved changes before closing.

The historical implementation retains a single editor buffer and a limited model scope. Multi-tabs, parameter editing and project navigation are separate changes. Interpreter distribution is not decided by this UI repair.

## 3. Acceptance criteria

- File-state tests cover failed or cancelled operations and dirty-buffer protection.
- Windows PE subsystem and redirected command-line behavior pass automated checks.
- The existing actual GUI and CAD regression passes on Linux and Windows.
- Native Windows file-picker behavior and visual usability require manual acceptance; a direct automated View action is not that acceptance.

## 4. Status and verification history

Historical repair. See [I021-01](../reports/I021-01.md). Manual usability acceptance is not established by the automated smoke checks.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0021-workbench.md).
