# I050 — Consistent toolbar and menu presentation (#149)

## Goal

Reduce visual clutter in the I049 workbench. The actual Windows screenshots show repeated framed secondary buttons, inactive Disconnect and a colored disabled Run.

## Change

Keep ordinary egui controls and both approved semantic palettes. Give secondary toolbar and diagnostic actions a neutral surface with hover/focus feedback. Use the existing accent only for an available Run action. Show Connect for Disconnected, Disconnect for Connected, both recovery actions for Failed, and a disabled state label for transitional states. Preserve existing modal and edit guards. Align File and Edit menu shortcut labels through the native shortcut_text property. Keep Settings and all existing actions available. No keyboard, connection, execution or permission change.

## Verification

- All seven connection states have the expected action visibility and availability. Failed keeps both recovery choices.
- Run remains gated on editable nonempty source and Connected; no execution during pending operations or modal dialogs.
- Existing shortcuts, GUI, Assistant admission checks and real SolidCraft checks pass on both platforms.
- Inspect actual dark and light rendered workbench screenshots, including the disconnected toolbar. Manual physical desktop acceptance is separate.

No new dependencies, palette changes or build infrastructure. Reference: I049 and the previous Remote; Lapce flat toolbar interaction.

Review of egui 0.37 TextEditState confirms undoer() clones the complete history. Keep Undo and Redo in the Edit menu and existing keyboard path instead of polling history on every toolbar frame. The first proposed toolbar duplication was removed before the earlier tests; no additional history cache or state owner.

## Current reconciliation

Preserve the current shared WorkbenchCommand dispatcher, named project target selector, Open Recent menu, parameter draft and local MCP guards. Do not copy older action handlers or reopen the Assistant execution path. Reuse the earlier presentation-only candidate #150; inspect the actual current screenshots before integration. No change to source admission, model execution or command permissions.

## Visual review correction

The first Linux screenshots (run 48974905916, artifact 16616709023) show the disconnected toolbar as intended, but the selected Output tab loses its visible selected surface when the inactive frame is disabled on all tabs. Retain the normal selected label for the selected tab and use the flat button only for unselected tabs. Copy and Clear use the same neutral presentation. Keep the existing selected state and click handling; inspect both themes again.
