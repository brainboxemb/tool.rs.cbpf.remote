# I059 — Correlated cancellation and uncertain staging (#168)

## Goal

Allow the trusted Run owner to request cancellation of exactly one in-flight SolidCraft command. Never use a document ID, active tab, inventory or a guest value as cancellation authority. The cancellation response is not a rollback or cleanup guarantee.

## Initial transport slice

Use the existing control protocol and its authenticated side-channel `control.cancel {owner}` (SolidCraft 0.61.0). For each cancellable scoped request, generate a fresh 128-bit random correlation value in the trusted Rust transport using the already locked getrandom version. Send it at the top level of the request, never inside CAD arguments. Publish one opaque, consuming cancellation handle to the trusted owner immediately before dispatch. It contains the original port, token, request ID and correlation value; no arbitrary cancellation operation is exposed. The receiving owner must not block registration; a cancel racing registration can return no matching request.

The handle opens a separate authenticated loopback connection and sends only the recorded owner. Correlate the returned original request ID and engine.execute method, and classify removed/stopped/already as acknowledgements only. All errors, absent, malformed, mismatched and not-cancellable replies leave the outcome uncertain. Do not retry or interpret a missing request as safe. Bound the total side-channel deadline. Preserve existing non-cancellable scoped requests and exact envelope. Never return the backend note or credential to the guest.

## Verification

- TCP stub: exact original request ID, method, fresh non-repeating owner, explicit target and empty folder scope; side-channel sends only the matching owner.
- Accept only matching acknowledgement; reject absent, malformed, wrong ID/method, unknown outcome, refused, disconnected and timed-out responses. No broad cancellation or retry.
- Invalid scope fails before registration or transmission. The existing scoped request path remains unchanged.
- Test both platforms with the locked dependency graph. getrandom is already present in the workspace; no new external version.

This slice is transport only. The Run lifecycle must still suppress late completion, interrupt the WASM guest, quarantine uncertain stages, and verify real backend cancellation and cleanup. Do not enable Assistant or claim cleanup on acknowledgement alone.

## Current DEV reconciliation
The earlier transport slice passed its five Windows stub tests but the combined build did not complete (run 48783244765). Use current DEV with separate build tracks. SolidCraft 0.61.0 server.rs still reads the top-level owner, implements cancel_by_owner and tests side-channel cancellation. Retain the current Communication action label and token redaction when carrying the owner in the request envelope. The previous request path must retain its exact envelope; owner never appears in trace output or guest arguments. No application Run or Apply wiring in this slice. Both platform builds and transport tests are required before integration.
