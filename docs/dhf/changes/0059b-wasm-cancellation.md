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

Use the current pinned S139 guest and separate secure-engine task on both platforms. Required shared checks remain in force. No product Run cancellation or CAD rollback is claimed by this slice.

## Real CAD cancellation boundary

Use the existing pinned independent_bodies model and disposable staged desktop fixture. A pre-cancelled evaluation creates no tab. Cancel immediately after the first actual SolidCraft write returns to the host, before accepting its response into the guest. Require one real Box of 24000 mm³ in the retained unsaved partial tab, no second native request, no successful guest result, and unchanged active and prior documents. A fresh evaluation on the same compiled guest creates two bodies (24000 and 3000 mm³) in a distinct stage, preserving the partial tab. Independent reference inspection must agree. This checks cancellation across a real write, not interruption of an in-flight native operation or rollback. The fixture owns teardown. Retain the current I030s aggregate fixture ceilings (120 s Linux, 180 s Windows) and existing outer process and job ceilings. No existing test is removed. If a ceiling is reached, retain the per-case evidence and review measured results before changing it.

## Current reconciliation

Reuse the prior guest watchdog and callback checks from #191 on current DEV, preserving I030s document-local verification and its per-case timing markers. Verify the partial and recovered documents independently using the existing engine-only desktop fixture. The cancellation handle from I059 is not wired to the guest or application by this change. A CPU interrupt does not cancel a blocking host callback. The application owner must still reject any completion racing revocation and handle uncertain stages. Keep the two build tracks independent. No new runtime or dependency.
