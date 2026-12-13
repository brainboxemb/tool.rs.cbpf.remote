# I105 — YAML editor and project activation (#277)

## Goal
Open YAML files as ordinary editable text, without activating or running a project. Keep the Project pane as an optional graphical editor.

## Change
File Open, Recent File and Explorer double-click open .py, .yml and .yaml in their own tabs. Explorer context menu Open Project and File Open Project retain explicit activation. Python opens retain project association. YAML tabs cannot run as Python; the existing model execution rules remain unchanged. Preserve source buffers and recent kinds. Use the existing bounded UTF-8 editor and project storage. Reject a YAML save if the file changed on disk since open, or if the same descriptor has a dirty graphical form. For a graphical save, prevent writing when that descriptor has a dirty text tab, and refresh a clean text tab after a successful save. For a successful text save, reload the clean active project settings without switching editor tabs; invalid YAML can be saved as text but must not be used by Run. Preserve errors and never silently overwrite a draft. Display project folder/name, path tooltip, Open proj.yml, saved target selection, empty import state and contextual import warning. No new dependencies or execution authority.

## Acceptance
Verify File, Explorer, Recent and explicit activation routes; YAML editing and save, dirty conflict protection, external edits, invalid descriptor repair, both editor and pane synchronization, preserved Python tabs and no CAD execution for YAML. Both Standard platforms, existing real GUI smoke and user guide. No change to Bracket geometry issue #253.
