# I041 — Verify actual successful Run result in Assistant context (#131)

## Goal
Close the remaining evidence gap between I038's real SolidCraft Run and I039's explicit retained result sharing. Reuse the same fixed benign Box source and deterministic local ACP peer. No product behavior change, automatic sharing, source authority, or new execution permission.

## Verification method
After the existing reviewed-source test has disconnected the first peer and deliberately run the known source, keep the same CAD connection and retained Run. Open a second explicit peer session in a separate fixture directory. Select the completed Run in Runs and explicitly add it to the Assistant draft. Send only the exact preview. The second peer records the received text and returns a complete Python block; a result-only prompt must not create an eligible source proposal. Disconnect and close the second peer. All interactions use the existing View actions.

The independent Python verifier compares the exact received JSON with a projection of the separately measured actual SolidCraft body and parameter table. Compare the diagnostic with the recorded Run diagnostic. Do not copy document identifiers, raw trace, source or paths as fields. The fixed fixture does not test arbitrary diagnostic redaction. Verify no additional CAD commands, no new Run, same retained result, original source and saved file, and unchanged geometry and inventory. Existing I038/I039 evidence remains.

## Acceptance
| Input / precondition | Expected |
| --- | --- |
| Ordinary fixed reviewed Run | Existing I038 one closed centered 1 × 2 × 3 mm box, 6 mm³; existing independent checks pass. |
| Second explicit peer session, selected current Run | Exact preview equals decoded peer message; no source or API attachment. |
| Actual CAD geometry and parameters | Received body count/name/closure/volume/bounds and display rows equal independent observation; diagnostic equals retained result. |
| Result-only response with complete Python block | No eligible proposal, no source modification or automatic Run. |
| Before and after feedback | Same CAD trace signature, selected history identity, source, saved file; existing inventory and geometry checks remain. |
| Physical UI and real provider | Manual acceptance, not claimed by synthetic peer. |

Use the same real SolidCraft process; no additional fixture framework or dependency. Record separate acceptance case UI-017 using the existing evidence file. The I040 package setup correction is independent.

## Implementation checkpoint
The second peer is separate from the original proposal peer and records only the exact synthetic fixture payload. The verifier derives the expected fixed-box result from independent SolidCraft measurement and parameter listing, using integral display values specific to this fixture. Actual diagnostic is compared with the recorded result; no general diagnostic redaction claim. Existing report case UI-015 remains, and UI-017 checks the feedback evidence separately.

## Refreshed integration check

The corrected I041 PR passed Linux and Windows on run 48597383837. Before merge, independent I040 changed the same verification module and temporary build selection, so the exact current DEV tree is integrated and rechecked. Retain the shared package installation helper and the exact I041 feedback checks; no changes to product behavior.
