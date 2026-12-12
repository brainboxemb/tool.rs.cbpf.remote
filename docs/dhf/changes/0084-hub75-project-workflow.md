# I084 — HUB75 project workflow (#221)

## Goal
Prove the shared project Run/Apply path with actual published catalog source, not only a small box fixture.

## Change
Extend I082's existing named-model GUI smoke mode to accept a fixed project descriptor for the actual Center Plain and Edge couplers. The fixture retains exact Python sources and independent expected YAML from catalog revision 14284b573cf9a4ce51a5efc4de27da65e9d2ea36. Store source/expectation blob hashes in a fixture manifest; verify them before copying to a temporary project. The descriptor uses shared relative import path '.'. Add an unsaved comment to the first entry, Run, Apply catalog Small dimensions, switch to Edge, refuse stale Apply, Run. Reuse the existing worker, test driver, measurements, report and source preservation checks; no new model implementation, runtime or permission. This branch is a draft dependent on I082 and source admission review.

## Acceptance
Three distinct closed bodies. Center Plain Medium 17837.386443570107 mm³, Small 6694.433405670594 mm³, Edge Medium 11788.368618484608 mm³; exact catalog bounds and eight parameters within the catalog tolerances (0.0001 mm, 0.05 mm³). Confirm stable CAD revisions, unchanged source and descriptor, previous CAD documents, independent source histories and distinct target fingerprints. No enlarged product or test deadlines without measured evidence. Both platforms required before integration; no claim that all ten targets have run.
