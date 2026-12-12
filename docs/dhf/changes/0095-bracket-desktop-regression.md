# I095 — Reproduce absolute hole entry failure on the desktop (#253)

## Goal

Reproduce the reported catalog Bracket Run failure using the same actual Standard executable, pinned CBPF source and SolidCraft desktop. Preserve the failure and the geometry observation rather than weakening a hole check.

## Inputs and verification

Use the unmodified catalog model at revision `59ae63141ead422b84b43157ddbee24fda987111`, path models/basic/bracket/cbpf/model.py, Git blob add45b8c4f874012148e0a9455dcd1916db3d7fd. Run the existing CLI in the existing desktop fixture once; retain stdout/stderr with the existing redaction. On failure, identify a distinct new unsaved CAD document, observe the partial geometry, receiver faces and the world-ray replies for the two nominal hole centres. Do not retry the model, modify the stage, activate another document, or replace a failing result with a pass. Read-only diagnostics must not hide the original error.

On success, independently measure one closed body, volume 22385.309769726144 mm³ ±0.01 and bounds [0,-30,-30] to [40,30,0] ±0.0001 mm. Verify that rays along the two Ø8 hole axes do not hit material from either side. Require unchanged earlier documents and source. These are the catalog nominal geometry expectations; the full cylinder/parameter verification remains in the catalog. Retain the observation on both success and failure.

## Acceptance

- Exact catalog source and independent nominal expectations; both platform actual desktop checks. Record actual response shape including frame, warnings, body, hits and topology without credentials.
- Keep the PR draft and the failed regression visible until the generic desktop/headless contract is resolved in CBPF or SolidCraft. The current MAIN promotion is a separate source checkpoint, not a release acceptance decision.
- No special model operation dispatch, frame relabeling, scope bypass, changed geometry tolerance or production change in this diagnostic step. Check I089 background document compatibility before integration.

## Repeat against SolidCraft 0.62.0

The 0.61.0 failure is retained in run 48991207871 and the issue. Repeat the same exact catalog source and unchanged CBPF pin on the released 0.62.0 desktop, with SHA-256 values from the release asset metadata. Reconcile the diagnostic branch with the current DEV control fixture, preserving I104's lazy GUI imports. This is a draft diagnostic dependency pin, not a DEV dependency upgrade. Do not merge on a failure; do not infer a fix from a version number. Keep both active and earlier document geometry checks and record the actual world-ray response.

## Minimal protocol parity regression

The 0.62.0 exact catalog repeat failed on both platforms in run 49014084210. Isolate the backend discrepancy from CBPF using the existing seeded 5 x 6 x 7 mm box. Use a fixed script with four rays (top face interior, edge, vertex, and miss), compare the released same-version headless CLI with the desktop's active and explicitly scoped background document. Record the raw results without credentials, preserve the original document geometry, revision and active document. Compare frame, hit/miss, body, face, edge/vertex, warnings, point, normal and depth. Do not silently substitute viewport results. Keep the existing Bracket check and original red acceptance; the new parity result is a separate acceptance condition. Download the SHA-256-pinned CLI only for this diagnostic branch; local diagnostic runs require SOLIDCRAFT_CLI, no application or permanent dependency change. Use existing Python module and CI infrastructure. The accompanying upstream report is a draft in this repository, not a submission on another repository.
