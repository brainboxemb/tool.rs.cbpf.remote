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
