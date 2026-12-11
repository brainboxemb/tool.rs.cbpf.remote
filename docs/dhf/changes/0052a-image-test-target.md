# I052a — Dependency image test target (#157)

## Goal

Restore the existing dependency-only build image after I052. The permanent product qualification remains independent of this maintenance workflow.

## Change

Cargo checks explicitly declared test target paths when parsing workspace manifests even if the required feature is disabled. DEV image run 48745368302 failed because the dummy workspace lacks crates/model-execution/tests/wasm_validation.rs. Create that empty file alongside existing dummy sources, before Cargo runs. Do not copy test implementation or enable WASM in the image. Keep the existing stale-pin fallback and separate image qualification unchanged.

## Verification

The ordinary PR checks must pass. The independent DEV maintenance workflow must publish the candidate and verify the actual mounted workspace offline. No image pin update until that evidence is green. No new dependencies, workflow, runtime or product change.
