# I050 — Consistent toolbar and menu presentation (#149)

## Goal

Reduce visual clutter in the qualified I049 workbench. The actual Windows screenshots show repeated framed secondary buttons, inactive Disconnect and a colored disabled Run.

## Change

Keep ordinary native egui controls and both approved semantic palettes. Give secondary toolbar and diagnostic actions a neutral surface with hover/focus feedback. Use the existing accent only for an available Run action. Show Connect for Disconnected, Disconnect for Connected, both recovery actions for Failed, and a disabled state label for transitional states. Preserve existing modal and edit guards. Align File and Edit menu shortcut labels through the native shortcut_text property. Keep Settings and all existing actions available. No keyboard, connection, execution or permission change.

## Verification

- All seven connection states have the expected action visibility and availability. Failed keeps both recovery choices.
- Run remains gated on editable nonempty source and Connected; no execution during pending operations or modal dialogs.
- Existing shortcuts, GUI, synthetic Assistant and real SolidCraft checks pass on both platforms.
- Inspect actual dark and light rendered workbench screenshots, including the disconnected toolbar. Manual physical desktop acceptance is separate.

No new dependencies, palette changes or build infrastructure. Reference: I049 and the previous Remote; Lapce flat toolbar interaction.
