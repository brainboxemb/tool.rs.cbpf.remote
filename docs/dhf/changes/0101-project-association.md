# I101 — Project association on source open (#269)

## Goal
Opening a Python file from File, Explorer or Recent loads its associated project and selects its exact named target, without executing the model or showing settings.

## Change
Use the existing editor open and descriptor owners. Route proj.yml from the ordinary Open action to the explicit project action. For a Python file, open/focus its canonical source tab and search for the nearest descriptor within the selected Explorer root or, when outside that root, the currently loaded project root if applicable. Otherwise check the source directory only. Load the descriptor asynchronously; use canonical target identity, not filename alone. For a helper, preserve the current target in the same project or use the first target in a newly associated project. Do not open a different entry automatically. Do not change the Explorer root on an implicit project association. An invalid descriptor or a dirty project draft prevents switching; preserve the source tab and report the problem. An unassociated file remains standalone and does not clear unrelated project drafts. No automatic execution, changes to file access or new execution permissions. The existing project Run and source admission guards stay in force. Explicit Save/Discard/Cancel on project switch remains a separate change.

## Acceptance
Test schema 1 and 2, exact canonical target selection, same-name entries in different directories, helper selection, nearest nested descriptor, standalone file and invalid descriptor. Verify editor and project drafts are retained when a switch is refused. Test ordinary Open/Recent/Explorer owner routes, unchanged descriptor bytes and no CAD traffic. Run focused Standard tests first; reconcile against I100 and run both-platform GUI checks before merge.

## Integrated GUI evidence
After I100 integration, the existing actual GUI smoke switches from Explorer to Project and back, preserves the dirty editor and workspace, and captures both themes. Selecting the empty Project pane is not an error. Verify the source-association and pane-switch results explicitly in the Python GUI verifier.
