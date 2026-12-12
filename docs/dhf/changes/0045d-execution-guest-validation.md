# I045d — Validate with the execution guest

Issue #231; follow-up to #173 and the earlier #187 experiment.

## Goal

Use the existing secure execution guest for source validation, without linking an application CAD handler. Keep the standard product and import-free validation path unchanged.

## Change

Invoke the guest's existing `validate_source` export with a fresh deny-only callback state. Any attempted callback invalidates the result, including errors caught by Python. The execution entry point retains the existing host-owned authorization and cancellation. The trusted build still supplies the exact guest. No new guest imports, features, product permissions or dependency changes.

## Acceptance

- Import-free Validator still rejects the execution guest.
- Actual pinned CBPF source yields the expected IR with zero CAD access. Bounded feedback distinguishes valid and invalid source.
- A caught premature callback cannot produce valid feedback.
- A subsequent Run on the same compiled engine succeeds using the existing fixture handler.
- Require fresh evidence in the execution probe and its identity check; test missing or contradictory evidence.
- Run independent secure-engine checks on Linux and Windows, preserving existing cancellation and document-local CAD checks.

No ordinary executable integration or source admission policy change.
