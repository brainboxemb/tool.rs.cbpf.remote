# I013b — Independent Python feasibility experiment (#33)

## 1. Purpose

Determine whether a small Rust library can execute trusted Python fixtures with controlled output, distinct errors and measurable cost.

## 2. Change and requirements

Use installed CPython 3.12 for the experiment only. Create an independent model-execution crate with standard Rust process/thread facilities and serde_json. Do not depend on the app, UI, CAD control, Forge Runtime or WASM.

The input is a fixed source string of at most 4,096 UTF-8 bytes, with no NUL, an explicit interpreter path and a positive timeout. Run the fixture in a fresh namespace. Return one JSON object or a typed error and bounded diagnostic. Read stdout and stderr concurrently, with 4,096-byte limits on each stream. Stop and reap the direct child on quota excess or timeout.

These trusted test fixtures never create descendants. The experiment is not a sandbox, an editor feature or a distribution decision.

## 3. Acceptance criteria

- The arithmetic result is exact; syntax and runtime errors are distinct.
- Fresh runs do not inherit globals. Recovery succeeds after errors, output overflow or timeout.
- Reject malformed/trailing output, invalid input and missing interpreter; enforce the exact output boundaries.
- The package builds and tests independently; record cold, warm and source-edit costs and actual execution durations.
- Verify Linux first, then Windows compatibility before integrating any candidate behavior.

## 4. Status and verification history

Reference experiment; not approval to ship installed CPython. See [I013c](0013c-execution-library.md) and the [DHF reports](../reports/README.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0013b-execution-experiment.md).
