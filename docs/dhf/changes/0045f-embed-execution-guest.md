# I045f — Embed the exact execution guest (#237)

## Goal

Prepare the isolated Remote variant for single-executable delivery without changing Standard or creating a second delivered worker. Continue I045d/e and the earlier #187 experiment under I072.

## Change

Add an opt-in embedded-wasm feature to the existing model-execution crate. The build script accepts only an explicit trusted guest path and checks it is a regular WASM file within the existing guest size limit. Cargo tracks the selected file and environment; the compiled host includes the exact bytes with include_bytes. The embedded constructor uses the existing checked Execution::new path. It never searches for a guest on disk or falls back to another evaluator. No default feature or root product dependency change.

Reuse the execution guest already built by the secure-engine task. The existing actual command probe compares embedded bytes with the current verified guest file and exercises the embedded constructor for real source validation and callback execution. The import-free validator and remaining fixture checks remain. Keep standard and secure-engine commands, artifacts and dependency checks separate. Changes to the manifest/build script may select shared checks and refresh the prepared image, but Standard must not require a guest or Wasmtime.

## Acceptance

- Missing, non-file, invalid-header and oversized embedded input fails the opt-in build. Standard does not require the variable.
- Actual execution probe compares embedded bytes exactly against its pinned guest input and records a separate successful embedded validation/Run observation. Guest import/ABI checks still apply; no ambient access or new host import.
- Both platform secure-engine tests pass, retaining cancellation, diagnostics, geometry and independent document checks. Existing Standard build/test proves no Wasmtime or guest preparation.
- No isolated application, release, permission or lifecycle claim. The later application variant selects the feature explicitly and tests its own relocated executable.
