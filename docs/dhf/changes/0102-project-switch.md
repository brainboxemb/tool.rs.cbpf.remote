# I102 — Save, Discard or Cancel before switching project (#271)

## Goal
When a user opens another project or selects another target while a project draft is dirty, present an explicit decision rather than only a log error. Never discard changes automatically.

## Behavior
The view owns one pending project action: explicit open, create, source association or target selection. Keep the existing ProjectPane guards as a second boundary. A clean action proceeds immediately; a dirty action queues a decision. A helper or the already-selected entry in the same project does not need a decision. Show the current descriptor and destination. Save uses the existing asynchronous atomic save; proceed only on success. A failure keeps the draft and decision, shows the error, and allows retry or Cancel. Discard explicitly restores the saved form before continuing. Cancel retains the loaded project, target and draft; an already-opened source tab remains open. For a target selection, retain the entry identity rather than a mutable index across save/reorder; reject a target that no longer exists. Do not refresh Explorer for the intermediate save. No automatic execution or permission change. Block competing edits, CAD actions and project actions while the decision is pending. Reuse existing modal conventions.

## Acceptance
Owner tests cover clean open, dirty Cancel, Discard, Save, failed external-change save, helper/selected-entry open, exact target identity, and existing source/recent history preservation. Confirm descriptor bytes and that CAD traffic is not triggered. Retain all existing project and editor tests. Verify on Linux and Windows; physical dialog acceptance remains manual. The empty Project pane and sidebar switching are already covered by I101.

## Combined verification
Reconcile I103's target form without replacing I102's pending action owner. Exercise the real GUI window with a dirty descriptor, capture the decision, then Cancel, Discard and Save through the same owner. Keep the existing source and descriptor byte checks and the no-CAD checks. Update the user guide and plan.

Visual check of the actual Linux capture exposed a partially transparent, top-left floating Window. Replace it with egui's centered input-blocking Modal, no fade-in, and use the same user-facing path formatting as the Project pane. Preserve exact original descriptor bytes in the discard smoke check, independent of CRLF/LF. No test threshold changes.
