# I047 — Reuse verified geometry between contiguous CAD cases (#143)

## Goal

Reduce repeated independent geometry reads in the existing isolated SolidCraft qualification without weakening any preservation or geometry check. No product or sandbox behavior changes.

## Baseline and scope

Native Windows job 149388722117, run 48612544266, passed. Of 304 inspect.measure calls (104.331 s), the seven primitive cases used 91 calls (33.766 s); the four representative cases used 96 calls (31.267 s). Each case measures all existing documents before a model run, then verifies them again afterwards. The next case can use that independently checked post-state as the expected geometry. Do not retain it outside the contiguous loop, across desktop restarts, or across independently controlled phases. The existing original-document revision checks, parameter checks, topology/volume/bounds tolerances, source preservation, active document and exact inventory checks stay intact.

## Implementation

For each of the two loops, capture initial geometry independently from the reference connection. On each later case, compare the pre-run inventory to the known document IDs, without replacing the expected geometry. After each model run and the existing activation/revision/read-only operations, independently measure every previous document and compare with its known geometry. Independently measure the new target and compare with the product result and the existing expected geometry checks. Carry the independently measured new target into the next case's expected inventory only after successful verification. No geometry reported by Remote is used as the retained baseline. Any unexpected inventory or geometry fails the qualification. No retries, batching assumptions or shared product state.

The number of calls removed is 39 for primitives and 36 for representative cases, assuming the same fixture inventory. Expected counts are 52 and 60, respectively. This is a calculation, not a measured improvement.

## Verification specification

| ID | Input / method | Expected result |
| --- | --- | --- |
| V01 | Existing independent fixture with initial geometry capture | Every document measured once initially; following case uses the prior verified baseline. |
| V02 | Alter original or previously created geometry after an earlier case | Next independent preservation check fails, including mutations between cases; baseline is not replaced. |
| V03 | Added, removed or duplicate document ID in the pre-run inventory | Refuse before executing the next case. |
| V04 | Real existing primitive and representative model cases on both platforms | All existing acceptance evidence and exact geometry checks pass; actual inspect.measure counts and timings compared with baseline. |
| V05 | All other existing control cases and product acceptance | Unchanged checks pass; no new dependencies. |

Separate draft and qualification from I046. Do not merge a failed build or block the sandbox implementation on this optimization.
