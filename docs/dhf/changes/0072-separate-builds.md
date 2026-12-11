# I072 — Separate ordinary product and WASM engine builds (#192, #195)

## Goal

Implement the maintainer's two-track decision from I071. The ordinary application must build and run its tests without building or testing the experimental WASM guest. The WASM engine must build and run its existing tests, including actual CAD, without building the ordinary application.

## Change

Keep existing Cargo packages, lockfile, Python tooling and GitHub workflow. Separate the existing WASM tests from the cbpf-source task into an explicit wasm task. Split the existing runner matrix into standard and secure-engine jobs, each with its own tasks, cache identity and evidence artifact. Keep the existing desktop setup and independent CAD measurements for the engine-only fixture; do not start or compile Remote in that fixture. Do not remove any isolation tests.

The current standard Cargo executable uses embedded-python and not Wasmtime. The secure-engine job is not yet a secure Remote release: a separate secure product build follows only after its execution path is accepted. No change to source admission, agent permissions, public interfaces or release authorization.

## Tests

- Ordinary GUI change selects a standard job only. WASM guest or host implementation change selects a secure-engine job only. Shared execution/transport/dependency changes select the affected jobs separately.
- A standard full test selection excludes the wasm task. Explicit local wasm runs do not build the ordinary app. Hosted full scope produces distinct jobs and evidence.
- Reject an incorrect runner track or mismatched plan. Verify that a failing engine task cannot mark a standard job failed. Both jobs independently preserve failed evidence.
- Existing native and WASM checks remain intact. Independently inspect geometry, parameter and sketch data in the engine-only desktop fixture. Do not claim a secure executable exists yet.
- Measure cache identity, Cargo freshness, build and test times separately. Correct cache scope in a separate measured change if necessary.

## Status

Candidate implementation. No test or release claim.
