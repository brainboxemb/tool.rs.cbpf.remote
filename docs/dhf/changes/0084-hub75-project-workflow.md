# I084 — HUB75 project workflow (#221)

## Goal
Prove the shared project Run/Apply path with actual published catalog source, not only a small box fixture.

## Change
Extend I082's existing named-model GUI smoke mode to accept a fixed project descriptor for the actual Center Plain and Edge couplers. The fixture retains exact Python sources and independent expected YAML from catalog revision 14284b573cf9a4ce51a5efc4de27da65e9d2ea36. Store source/expectation blob hashes in a fixture manifest; verify them before copying to a temporary project. The descriptor uses shared relative import path '.'. Add an unsaved comment to the first entry, Run, Apply catalog Small dimensions, switch to Edge, refuse stale Apply, Run. Reuse the existing worker, test driver, measurements, report and source preservation checks; no new model implementation, runtime or permission. This branch is a draft dependent on I082 and source admission review.

## Acceptance
Three distinct closed bodies. Center Plain Medium 17837.386443570107 mm³, Small 6694.433405670594 mm³, Edge Medium 11788.368618484608 mm³; exact catalog bounds and eight parameters within the catalog tolerances (0.0001 mm, 0.05 mm³). Confirm stable CAD revisions, unchanged source and descriptor, previous CAD documents, independent source histories and distinct target fingerprints. No enlarged product or test deadlines without measured evidence. Both platforms required before integration; no claim that all ten targets have run.

## Test fixture arrangement
Run the HUB75 workflow in a separate disposable SolidCraft session using the same installed desktop and exact relocated Remote executable. Seed the original 5 × 6 × 7 mm body as in the other desktop checks. Verify that body and the complete session inventory before and after the three target operations. Keep the existing standard desktop suite, including its scope checks, unchanged. Do not retry uncertain writes or change timeouts, geometry tolerances or admission rules. The two desktop sessions must both pass; this arrangement does not prove that the Windows timeout was caused by accumulated tabs.

## Failure diagnosis
The separate-session experiment must retain the existing command and model deadlines. When the catalog GUI test completes a Run or Apply, or fails, record bounded Communication metadata for the last application action: phase, action elapsed time, omitted-row count, operation, status, request ID and elapsed time. Keep stdout as the existing verification result and retain the diagnostic on stderr on both success and failure. Do not record arguments, responses, source text, token or document IDs. An unavailable trace is reported as unavailable; it does not turn a failure into success. Record the failure once even if the close action takes multiple frames. Verify the metadata selection with a unit test and the unchanged catalog model on Linux and Windows. Use the resulting measurements to distinguish a slow individual request from accumulated model execution time before proposing a correction.
