# I081 — Open Recent (#214)

## Goal
Reopen recent folders, projects and source files without browsing again.

## Change
Add File > Open Recent using the existing open owners. Keep 20 workspace items (folders/projects) and 20 files, newest first within each group; full paths and remove/clear actions. Record successful explicit folder and project loads and source opens, not background refresh/save or failed opens. Reopen never runs a model. Retain normal edit guards.

Persist only kind and canonical path in a bounded JSON file, atomically via existing tempfile and serde_json dependencies. Windows: LOCALAPPDATA/CBPF Remote/recent.json. Linux: XDG_CONFIG_HOME/cbpf-remote/recent.json or HOME/.config/cbpf-remote/recent.json. Missing file is empty; malformed or oversized history reports a nonfatal warning, no implicit overwrite until explicit mutation. Smoke tests use an isolated temporary file or in-memory history. No trust or authorization granted by history. Single application session owns the list; concurrent instances are last successful writer, no merging.

## Acceptance
Unit tests for group ordering, deduplication, bounds, round-trip, invalid input, clear and missing file. Owner test reopens files/folders/projects through normal actions, retains dirty tabs/settings, and handles missing paths without moving them to top. Linux and Windows build and GUI checks; manual menu appearance remains separate. No runtime, dependency, or CAD path change.
