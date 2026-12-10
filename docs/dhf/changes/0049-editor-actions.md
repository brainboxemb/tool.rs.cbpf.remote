# I049 — Standard editing actions (#147)

## Goal

Make ordinary editing controls predictable and reduce toolbar clutter. The previous Remote is the visual reference; its Edit menu did not expose Undo/Redo either. The existing pinned egui 0.37.0 text editor already maintains per-tab undo history, including accepted Assistant replacements.

## Change

Expose Edit > Undo and Redo with standard shortcut labels and disabled state based on the existing undoer. Keep Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z in the source widget. Use that same undoer for menu actions; do not add a second history or copy the history on each ordinary render. Update the source revision on text changes, restore cursor selection, preserve other tabs and saved bytes. Keep the existing workbench edit guard. Use native shortcut labels for clipboard actions. Remove redundant Save As and Close tab from the main toolbar; both remain in File and the existing tab close control. No product execution, grants, dependencies or CI infrastructure changes.

## Verification

- No history: Undo/Redo unavailable. Menu and keyboard actions use one shared history.
- Accepted replacement, then menu Undo, then keyboard Redo: exact Unicode source and cursor, no old capture revival, no saved file or other tab changes.
- Menu Redo after keyboard Undo; independent tab histories and new edit invalidates Redo.
- Existing source editor, GUI, Assistant and real CAD checks on Linux and Windows.
- Visual acceptance of toolbar and Edit menu in both themes; actual Windows screenshot required before visual acceptance is claimed.

## Additional visual feedback

Restore the previous Remote's visible two-line diagnostics grip, drag and double-click collapse/expand, with bounded height. Use a frameless close control on each editor tab, retaining its hit target and save guard. Actual visual acceptance is pending.

## Explorer visual feedback

Keep the current local-only file inventory and double-click actions. Use a compact header with right-aligned close control, concise folder and refresh actions, root basename with full path on hover, and a consistent file-tree row style. Keep non-openable entries visibly distinct. Long paths must not consume several lines of permanent chrome. Preserve selection, folder expansion, scan limits and the existing edit guard. Review narrow and expanded panes in both themes.

## Combined visual qualification

Integrate the already separately qualified I048 Assistant changes and merged I047 fixture into I049 for a single actual workbench candidate. Use the existing deterministic project and Assistant GUI checks with the renderer's root viewport screenshot callback. Capture dark and light workbench, disconnected Assistant setup and connected chat from synthetic data, with no external screenshot service, extra dependency, or normal-session capture. Actual screenshots accompany existing GUI evidence; native pop-out and real-provider acceptance remain separate.

## Lapce reference

Maintainer suggested Lapce on 2026-12-10. Inspected https://github.com/lapce/lapce at fbd06b35ba353d19e09a211509d902a2eb3ca294, especially lapce-app/src/file_explorer/view.rs, panel/view.rs, editor_tab.rs, defaults/dark-theme.toml. Useful patterns: distinct disclosure and file/folder icons, stable indentation and row height, full-row hover/selection, separate panel/editor backgrounds, compact tab chrome and panel resizing. Lapce uses Floem, not egui. Use the interaction/design patterns in the existing toolkit; no framework migration, third-party icon redistribution or change of the maintainer's approved colors.

Lapce tab rendering reference: lapce-app/src/app.rs, editor_tab_header (file name and close control in the same tab, active underline). The Remote keeps its own colors, groups tab controls, displays a compact parent/file breadcrumb and uses a flat full-row file tree with reserved disclosure and native line-drawn folder/document symbols. The Assistant uses one selection control instead of repeating the same agent in two places. All actual launch, source, save and file-inventory guards stay unchanged. GUI evidence uses a synthetic catalog folder, not a user's files. No third-party artwork copied.

Additional review found that egui's add_undo does not clear the redo branch. Feed an accepted new edit through the existing undoer's state transition before recording its explicit undo point. Verify that a new replacement after Undo cannot resurrect the abandoned replacement and does not change another tab. Add focused tree row geometry/elision and diagnostic height-bound checks. No additional undo history.

The actual disconnected Assistant fixture also switches to its native viewport and back before explicitly connecting. It observes the actual enabled Connect rectangle in both viewports and verifies no process launch during dock changes. Root framebuffer images are still the visual evidence; a native popup screenshot and manual provider acceptance are separate.

Visual review of the real Linux render from 46fdc010 found an unsupported chevron glyph in the diagnostics collapse control. Draw the icon using the same native line strokes as the file tree. Include the native/docked Connect visibility in the existing Assistant GUI acceptance result.
