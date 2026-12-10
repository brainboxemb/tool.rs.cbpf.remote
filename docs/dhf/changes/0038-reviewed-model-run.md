# I038 — Verify the reviewed-source to SolidCraft workflow (#125)

## Goal

Verify the full existing workbench path: explicitly share an unsaved source, review and accept a known replacement, disconnect the Assistant, then deliberately Run the accepted source using the ordinary model action. No agent execution authority, automatic run, new runtime or dependency. This is a verification change, not a decision to trust arbitrary generated source.

## Existing work

I035–I037 preserve exact source identity, a local review, and explicit unsaved replacement. I017/I030r already provide the ordinary model action and independent CAD measurement; I032 records the exact accepted Run source and result. Reuse the current `View::run_model`, `History`, Assistant smoke and actual SolidCraft verification process. The previous Remote at 6a236ac32bbc6cfce22b17c67fce7bf1191732b3 separates application and execution and documents a restriction on AI-originated execution until isolation is available. The current trusted-local-source execution path is not a security sandbox. This check uses only a deterministic fixture with known benign CBPF source; it does not certify arbitrary AI code or change execution policy.

## Implementation scope

- Retain the existing disconnected Assistant smoke and its exact context, denial, cancellation, stale/replay refusal, no-CAD and saved-file checks.
- Reuse the same synthetic peer and review/approval actions in the existing actual SolidCraft fixture, in an additional explicit test mode. Require zero CAD trace and no pending command until the Assistant has disconnected and the accepted source matches the active editor.
- Drive the ordinary Run action separately. Use the fixed source `from cbpf import Box\nmodel = Box(1, 2, 3)\n`. Never run a real provider response as a test fixture.
- Associate the completed Run with the active editor capture and exact action ID in Run History. Independently inspect the resulting SolidCraft document, not a simulated callback.
- Verify blocked local approval while an existing modal or unapplied parameter draft prevents editing. Keep the existing guard and owner-side checks.
- Store additional executable-specific evidence through the existing verifier/report; no second test framework. No new application execution path, MCP endpoint, agent filesystem grant, automatic Save/Run or dependency.

## Verification specification

| ID | Input / precondition | Expected observation |
| --- | --- | --- |
| V01 | Explicit context, eligible synthetic reply, selected replacement | Exact unsaved editor text equals the reviewed replacement. File and background tab unchanged. Existing disconnected smoke remains green. |
| V02 | Before separate Run action, after local approval and agent disconnect | No pending CAD request; trace contains zero commands. The agent has no editor or CAD handle. |
| V03 | Invoke ordinary Run on that active source | One accepted Run, one new unsaved CAD document, source capture matches exact selected buffer and existing tab/path; history result binds to returned document. |
| V04 | Independently inspect new document | One closed body, volume 6 mm³, centered bounds [-0.5,-1,-1.5] to [0.5,1,1.5] mm, tolerance 0.001 mm / mm³; GUI measurement equals independent measurement. |
| V05 | Independent document inventory and prior document measurements before/after | Exactly one new document; existing documents and original revision preserved. New document active and unsaved. Source file unchanged. |
| V06 | Pending modal or parameter draft during a local approval | Owner refuses, leaves source and candidate unchanged; ordinary approval still possible after clearing guard. |
| V07 | Rejected, cancelled or stale proposal | Existing I037 checks remain; no additional execution authority. |
| V08 | Real configured provider / physical interaction | Manual acceptance, not inferred from deterministic fixture or native GUI smoke. |

Use the same real SolidCraft session and Python verifier that already perform I017 and I031 GUI geometry checks. Keep the additional scenario's evidence separate from disconnected UI-013. Report measured execution time and exact binary identity. No performance threshold is introduced.

## Status

Design prepared while I037 qualifies. Integrate with qualified I037 DEV before implementing the dependent test.

## Implementation checkpoint

I037 PR #124 passed both platforms and was merged at 299059517f9e5c61f296531a6d15e5ad954f7105. The permanent DEV check is separate. The independent fixture helper is integrated with the exact I037 verification keys; the additional connected test executes only the fixed expected source, after disconnect and after a separate ordinary Run action. Connection itself is allowed only the existing read-only revision/document-list observation before Run.

The existing Assistant smoke is still executed with no CAD connection. Its guard check drives the actual approval owner with a local synthetic parameter observation and the existing Settings modal flag, restores both guards, and verifies that the same candidate can still be approved. UI-014 records that check. The separate control fixture launches the same deterministic peer in an explicit fixed-source model smoke mode, disconnects it before connecting to SolidCraft, verifies only the standard connection reads before ordinary Run, then independently verifies inventory, previous document geometry and the new box. UI-015 records that result. The test mode checks the fixed source before executing; it is not an API for arbitrary Assistant execution.

## Integration

PR #126 and permanent DEV passed both platforms. See [I038-01](../reports/I038-01.md). Manual real-provider acceptance remains separate.
