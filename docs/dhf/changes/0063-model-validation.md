# I063 — Restore revision-bound model validation feedback (#178)

## Goal

Restore the former Remote's model_validate tool. The agent can check an exact authored model revision and correct its source without CAD execution.

## Change

Adapt the old revision-bound nonblocking validation service to the current Editor, with the I052 zero-import Validator as the actual worker adapter. No automatic syntax debounce or project validation in this slice. One worker, bounded pending entries and exact source snapshots. Repeated requests for the same revision poll one job. Discard a completed result if the source changed or the model closed. A disconnected/missing worker reports unavailable, never native fallback.

Keep the former tool arguments model_id and revision. Return pending/checking/valid/invalid/unavailable/empty, stage, bounded diagnostics, and cad_executed=false. A valid result means successful CBPF model loading only, not valid geometry. Actual guest model-load exceptions are invalid; setup, boundary and resource failures are unavailable. Do not return raw IR or invent source coordinates. The scoped grant must authorize the model and exact revision before validation is requested.

## Verification

- Actual I052 guest produces valid, invalid and unavailable outcomes through the adapter; preserve existing IR and negative capability tests.
- Owner tests cover pending/checking/completed, same-revision polling, stale completion and closed source; scoped tool rejects wrong model, revision, blocked and revoked access. Missing worker never reports valid.
- No CAD calls, no save, no external agent connection. Existing application tests and isolated WASM tests on both platforms. The standalone guest tests verify the actual adapter; application owner tests use deterministic results to avoid compiling both interpreters into the GUI test.
- Product wiring follows the common isolated Run migration and contained provider. No new dependency or delivery architecture.

## Status

Implementation and qualification pending.
