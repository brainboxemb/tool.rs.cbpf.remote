# I086 — Reuse one compiled WASM module across live CAD checks (#235)

## Goal

Remove redundant Wasmtime compilation from the independent live CAD verification without reducing any checks or sharing mutable guest state.

## Current observation

Run 48977034536: live CAD fixture 57.788 s Linux and 134.828 s Windows. The initial negative phase includes one compilation (15.473 / 23.856 s); generic and document-local groups compile the same bytes again. The exact individual compilation time is not yet isolated. These times are baseline observations, not acceptance limits.

## Change

The existing fixture constructs one ExecutionProbe from the pinned guest. Transfer its underlying Execution to the generic and document-local groups rather than compiling two more modules. Every evaluation still creates its own Store, guest instance, deadline watchdog and callback state; each CAD stage keeps a fresh host target and connection. Preserve the existing fixture handler and independent inspections. Add a separate compile timing and retain per-case timings and an explicit shared-module count in the evidence. No new dependency, cache, test framework or production API grant. Keep current deadlines and exact guest identity checks.

## Acceptance

- Actual fixture compiles once and runs all existing primitive, generic, document-local, negative and cancellation cases on the same module.
- Refused or cancelled runs still cannot affect the next evaluation. Existing partial and original CAD document checks remain exactly as before.
- Measure actual compilation and aggregate fixture wall time on both platforms. Report runner and cache conditions; do not claim a controlled timing comparison where conditions differ.
- Ordinary product remains independent. No change to execution semantics or production admission.
