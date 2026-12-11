# I054a — Restore the dependency-only build image (#171)

## Goal

Keep the existing prepared build image usable after I054 adds an explicit CAD test target to the model-execution manifest.

## Change

The manifest-only dummy workspace must include every explicit test target. Add the empty `tests/wasm_cad.rs` file beside the two existing dummy WASM test targets in the Dockerfile. No source code or SolidCraft enters the image. Keep the existing locked dependency build and cleanup.

## Verification

- Cargo can parse the exact manifest and locked workspace while building the image.
- The candidate image builds and publishes, then its existing independent qualification passes.
- Ordinary DEV remains green; no application or sandbox behavior changes.

## Status

DEV image publish run 48762193947 failed before compilation because the explicit test target was absent. Candidate fix and qualification pending.
