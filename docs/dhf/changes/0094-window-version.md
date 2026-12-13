# I094 — Move version information out of the status bar (#254)

## Goal

Put product identification in the window title, not in the workbench status bar.

## Change

Use `CBPF Remote v0.1.0` as the native window title, deriving the version from Cargo metadata. Preserve the existing Help > About dialog. Remove the lower-right version and Preview label. The bottom bar continues to show connection state, pending parameter changes and Problems. No other layout or runtime change. Do not claim a stable release based on the displayed version.

## Acceptance

- Unit test checks the title against the Cargo version.
- The normal native window uses that title. GUI smoke, palette and ordinary desktop checks pass on Linux and Windows; physical visual acceptance remains with the maintainer.
- The status bar no longer contains product version text; About still reports the version and trusted local runtime limitation.
