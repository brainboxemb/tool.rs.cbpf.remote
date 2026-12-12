# I106 — Project association on editor tab selection (#279)

## Goal
Keep the project and selected target consistent when a user selects an existing Python tab or closes the active tab. Reuse the ordinary Open behavior from I101 and the explicit dirty-project decision from I102.

## Change
Editor tab clicks report selection to the existing View owner. The owner selects the saved buffer, associates the nearest project within the existing workspace boundary, and selects the exact saved target when present. Closing the active tab associates the newly selected buffer; closing an inactive tab does not change the project. Python Open retains its current behavior; a YAML or standalone tab does not activate a different project. No Recent history write on tab focus. Preserve unsaved buffers and the Explorer root. With dirty settings, show the existing Save/Discard/Cancel decision; Cancel leaves the source selected and retains the current project. Run/Apply refuse an associated source when its descriptor has not been activated. They do not execute YAML or grant new source authority. A successful project load does not execute or open an unrelated source.

## Acceptance
Owner tests: select existing tabs across projects and named targets, preserve dirty buffers and Recent, select a helper/YAML/standalone tab, cancel a dirty project switch and verify Run refusal, then discard and retry; close active/inactive tabs and check association. GUI input test checks a real tab click reports selection without changing the owner until handled. Extend actual project smoke to switch between two existing named target tabs, retaining all prior no-CAD and dirty-buffer checks. Standard Linux and Windows; no new dependencies.
