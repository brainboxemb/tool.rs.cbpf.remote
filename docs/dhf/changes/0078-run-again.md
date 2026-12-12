# I078 — Run again after repeated Apply (#209)

## Goal
Complete the ordinary editor Run/Apply/Run workflow requested in #195. Verify that Apply modifies a generated CAD document, not the editor source or the next Run's source values.

## Change
Extend the existing actual GUI parameter fixture after its first Run, two Applies and read-only history checks. Restore the exact unsaved source text with a new editor revision; submit Run through the same workbench dispatcher. Do not introduce a separate GUI mode, runtime, CAD command or source grant. Keep all existing tests and evidence for the first three documents.

## Acceptance
- The ordinary fixture produces four distinct unsaved CAD documents with volumes 56980, 70520, 68000 and 56980 mm³ (±0.001), respectively. Verify each independently, including closed body, expected bounds, all five parameter values and expressions and stable captured document revision.
- The second Run uses width 80 and wall 3 from the restored unsaved source, not the previous Apply overrides. No applied-parameter record on either Run; both Apply records retain their exact prior document, revision and changed values.
- Preserve the original CAD inventory and geometry, both unsaved editor tabs, the source file and the first three history records; verify the fourth history record is the actual completed Run. Browsing history still issues no CAD requests. Communication identifies two Run actions and two Apply actions.
- Extend the existing executable report (UI-018), verify missing or inconsistent fourth-document evidence fails the case. Linux and Windows actual desktop tests. No new execution authority or release claim.
