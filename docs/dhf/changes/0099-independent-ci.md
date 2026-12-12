# I099 — Independent stable and release CI scopes (#264)

## Goal

Do not build the secure engine or repeat build benchmarks for an unrelated Standard promotion. Keep the tests required by changes to shared code. Allow each track to obtain its own exact-source release test results.

## Selection

Use the existing changed-path resolver to identify affected tracks. For a PR to MAIN and a product push on MAIN, expand the affected tracks to their complete required test scope on Linux and Windows. Standard scope is build, test, transport, execution, cbpf-source, gui and control. Secure-engine scope is wasm. A shared or unknown source change selects both. Documentation-only changes have no product jobs. Tooling-only changes retain module tests. Do not select performance automatically.

For a manual GitHub Actions run, provide a choice of standard (default), secure-engine, all, or performance (full Standard plus explicit performance measurements). Read the choice from the actual workflow_dispatch event payload, validate it, bind it to the planner/runner evidence and ignore temporary build.yml selections for this explicit run. Reject invalid or unavailable dispatch data. This produces track-specific test evidence, not public release approval. A manual run cannot replace mandatory source-promotion checks. Keep explicit local tasks and existing temporary selection behavior unchanged.

The current DEV to MAIN promotion contains changes to shared code and may still need both tracks. It is not the same operation as Standard release acceptance. Do not silently drop shared tests, interpret a failed secure run as passing, or authorize publication of binaries before existing license and product acceptance requirements are resolved. No timeout change in I099.

## Tests

- Standard-only MAIN PR and push: exactly two Standard jobs, no wasm or performance.
- Secure-only MAIN PR and push: exactly two engine jobs, no Standard binary.
- Shared and unknown source changes: both tracks, both platforms, no performance.
- Docs/module-test-only stable events: no product builds.
- Manual choices: exact intended tasks and matrix, no stale/temporary override, invalid input rejected, explicit performance only.
- Existing DEV changed-path selection, exact checkout binding, task execution and failure behavior remain intact.
- Run existing full required CI for the shared resolver change. Inspect planner and both-platform test results. Confirm separately with actual manual Standard dispatch once integrated; no new CI framework or duplicated workflow.
