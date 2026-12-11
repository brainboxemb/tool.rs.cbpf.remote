# I059b — Interrupt cancelled WASM evaluation (#190)

## Goal

Allow the trusted Run owner to interrupt guest CPU work without waiting for a CAD callback. Continue I059 and I045b without changing the product architecture.

## Change

Add a host-owned cancellation flag for one evaluation. Keep the existing execution API for callers without cancellation. Reuse the epoch watchdog to observe cancellation and interrupt guest execution. Check cancellation before starting, before and after each trusted callback, and before returning a successful result. A cancelled flag is never reset or reused by the evaluator.

No guest import, dependency or native fallback is added. A blocking host callback remains subject to its own I/O deadline; cancellation cannot undo an already dispatched write. The Run owner must separately suppress stale publication and integrate I059 request cancellation. Assistant stays disabled.

## Acceptance

- A pre-cancelled evaluation performs no callbacks.
- An actual guest CPU loop is interrupted by the epoch watchdog before the normal deadline, independently of fuel exhaustion.
- Cancellation observed during a synthetic callback produces failure even if the guest catches the error.
- A fresh evaluation on the same compiled module succeeds after cancellation.
- Existing non-cancelled execution and validation retain their behavior.

Use the actual pinned guest and existing CBPF source verification task. Linux-first independent qualification; both-platform product checks remain required after reconciliation with I045b. No product Run cancellation or CAD rollback is claimed by this slice.
