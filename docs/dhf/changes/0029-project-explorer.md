# I029 — Local Project Explorer (#82)

## 1. Purpose

Restore the established local folder and project navigation workflow so that the user can open and organize CAD source files without leaving the workbench.

## 2. Change and requirements

Reuse the previous Remote's [folder inventory](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/src/explorer.rs), [Explorer panel](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/src/explorer_ui.rs) and [project descriptor](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/src/project.rs). Preserve I028's editor and diagnostics.

### Local folders

- Open Folder selects a local directory. Show a resizable left Explorer panel. The user can hide it, reopen it and refresh explicitly.
- Scan outside the GUI frame. Limit the inventory to 4,096 entries and 24 directory levels. Exclude symlinks, directory junctions and common generated directories. Indicate skipped entries or incomplete scans.
- Show directories before files and highlight the selected source. Double-click a Python file to open it through the ordinary editor action. Do not execute it, replace unsaved text, or grant access to another process.
- Report scan and open errors in Problems and preserve the previous inventory when a refresh fails.

### Project descriptors

Keep the previous project file format. Example:

```yaml
schema: 1
entry: model.py
import_paths:
  - ../../../components/**/cbpf
```

Open `proj.yml` in the project settings form, not a Python tab. Retain the ordered list, explicit Create Project and Save operations, bounded parsing, existing-file protection and external-modification checks. Do not invent a new YAML parser. Review the existing serializer and lock its dependency only when the settings implementation is added.

Project settings do not grant permission to execute a project or resolve imports. Until the existing CBPF execution path supports the configured project inputs, explicitly refuse associated project execution that would otherwise ignore them. Do not copy the old Runtime or WASM preprocessing code. Qualify multi-file execution separately.

## 3. Acceptance criteria

- Independent inventory tests cover nested folders, sorting, refresh, entry/depth limits, symlink or junction exclusion and out-of-root refusal.
- Actual GUI test opens a folder, displays its entries, opens a Python file into an independent editor tab, refreshes the tree, and preserves earlier unsaved source. A scan failure appears in Problems; the window stays responsive.
- Project settings tests cover valid and invalid descriptors, unknown fields, relative paths, ordered import paths, create without overwrite, unchanged save and refusal of externally changed descriptors.
- The GUI opens and saves the real project descriptor without changing the model source. Unsupported project Run is refused with a clear message.
- Manual Windows acceptance covers selecting a folder and opening a project through the native dialogs, cancellation without state changes, and mouse-driven navigation. Programmatic GUI smoke is not evidence of physical dialog interaction.
- Retain the full I028 clipboard and diagnostics checks and the I026 CAD checks. Deliver the exact qualified single executable with its report.

## 4. Status and verification history

The milestone is agreed. The existing inventory and UI were reviewed on 10 December 2026 while I028 qualification was running. This change is not yet qualified. The original candidate was based on the pre-palette I028 branch. Reconcile only the I029 delta onto the integrated I020a DEV baseline, retain palette acceptance UI-004 and add Explorer acceptance UI-005. Do not integrate I029 until I020a permanent DEV and independent image/cache checks are complete. The locked YAML serializer and temporary-file library support descriptor parsing and atomic persistence; dependency inputs change in this milestone.
