# I080 — Named project targets (#213)

## Goal
Select one model entry from a shared project descriptor, for example the ten HUB75 Frame Coupler variants.

## Change
Schema 1 retains entry/import_paths. Schema 2 uses an ordered targets list of name/entry and shared import_paths; no entry field, empty list, duplicate name (case insensitive) or duplicate entry. Maximum 128 targets. All entries must resolve to regular Python files within the project, without symlink redirection. First target is the default; preserve the selected name and entry when reloading or saving unchanged target identity. The existing settings form supports explicit conversion from schema 1 and add/remove/reorder/rename. No catalog-specific parser.

Show a target dropdown beside Run when editing a file inside the loaded multi-target project. Selection opens or focuses its editor tab without running, discarding changes or saving. Run in that context focuses the selected entry before capturing its current source. A file outside the loaded project remains a separate ordinary source. If a multi-target descriptor is encountered but not loaded, ask to open the project before Run. Refuse stale descriptor or unsaved settings; prevent changing target during pending parameter changes or actions. Apply must match the captured target, descriptor and source revision; do not inherit another target's values. Existing source admission is unchanged. Existing schema 1 behavior remains unchanged.

This change starts on current DEV. Project import execution still depends on I073 and its admission review. Do not silently ignore import paths or enable execution of unknown or agent source. Integration of multi-target imports and the actual HUB75 family is a separate acceptance gate before the complete feature can be called finished.

## Acceptance
Schema 1 roundtrip; schema 2 ordering and validation; reject missing, escaping and duplicate entries; atomic save retains external-edit guard. Test actual owner selection and dirty tabs, no CAD traffic on selection; reject helper execution, stale descriptor and stale Apply binding. Actual GUI and CAD runs on both platforms after I073 is reconciled, including two distinct targets, repeated Apply and retained documents. No new runtime or dependency.
