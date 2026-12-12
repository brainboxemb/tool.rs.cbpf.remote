# I091 — Build the isolated Remote variant through the shared workbench (#247)

## Goal

Deliver the approved isolated variant of Remote as one executable, using the existing workbench and Run/Apply owner. Do not make Standard depend on Wasmtime or a guest build. This is the next application step, not another standalone interpreter experiment.

## Prerequisites

I045f embeds the verified guest. I088 carries exact source filename. I087 supplies explicit model callback scope. I089 keeps the original CAD tab active and confirms Apply before activation. I090 transfers the sole connection through the shared callback owner. Require their integrated test results before implementing the combined product. I086 is independent performance work, not an admission requirement.

## Proposed implementation

1. Root Cargo features: default standard selects embedded-python; explicitly selected isolated-product selects embedded-wasm. Reject both or neither for the application. Use one Cargo workspace and lockfile, existing dependencies and one executable per variant. The isolated executable cannot enter the ordinary internal model mode. Missing or invalid embedded guest fails build or evaluation, never fallback. A fixed executable identity command reports selected variant, exact embedded CBPF revision and guest identity; no caller flag chooses engine at runtime.
2. Keep the existing connection worker and model_run owner. Compile the trusted embedded module on first use and retain it on the worker, not a mutable guest instance. Pass exact captured filename/source, a fresh cancellation flag and the existing owned CadRun through the synchronous guest evaluation. Recover the same connection before independent inspection. Project result and bounded diagnostics into existing RunResult. The common stage, parameter batch, readback, publication and history paths remain shared. No second GUI, socket or CAD command implementation.
3. Add a secure-product task/track to the existing modules/ci resolver and matrix. It prepares the exact pinned execution guest once, builds with cargo build --locked --no-default-features --features isolated-product, and tests the actual executable through the existing GUI and control verification. Reuse build.py and verification functions, not a parallel workflow. Name artifacts by variant and platform; preserve independent standard and secure-engine jobs and caches. Shared app changes select both products once supported; engine-only checks do not build the GUI. Standard retains its current default invocation.
4. The isolated variant retains the current restrictions on external Assistant launch and model admission until the relevant existing I043 lifecycle and effect requirements pass. It must not expose arbitrary host tools. First acceptance uses explicit fixed source fixtures in a disposable desktop. Project helpers require an explicit immutable source-bundle input; do not silently substitute host filesystem imports, a second evaluator or source rewriting. I045c remains a separate Standard provenance decision.

## Verification

| ID | Input / action | Required observation |
| --- | --- | --- |
| P01 | Default Standard build without guest variable | No Wasmtime in selected graph, no guest build or runtime file, existing checks pass |
| P02 | Isolated-only build | Exact guest hash equals verified build input; no embedded host RustPython or ordinary worker mode; one executable; both/neither selection refused |
| P03 | Relocate exact binary to an empty folder | Launch and run without Python, CBPF checkout or guest file; exact artifact SHA-256 |
| P04 | Actual box, parameter_box, sketch_plate and independent_bodies | Same normal CLI/GUI and local MCP owner; independent geometry and parameter observations; same named source and RunResult |
| P05 | GUI repeated Apply and Run again | Exact parameter changes, separate unsaved target, original geometry/revision and source bytes preserved |
| P06 | Syntax/runtime error, forbidden callback, missing source and invalid guest | No success or fallback; no CAD traffic for source load failure, no new stage on refusal before creation |
| P07 | Cancel guest CPU work and cancel after completed CAD write | No further accepted callback or successful publication; distinguish partial stage, preserve original, next valid Run succeeds; no rollback claim |
| P08 | Output, filename, validation | Exact bounded diagnostic, correct source identity, no CAD access during validation |
| P09 | Build selection and report | Separate Linux/Windows Standard, secure-engine and secure-product evidence; no unrelated variant failure blocks another unless shared requirement fails |

Use actual SolidCraft 0.61.0 and the pinned CBPF source; retain the existing test expectations and record separate preparation, compilation, evaluation and desktop times. Compare independent model geometry instead of reimplementing CBPF semantics. A green build alone is not product acceptance or an agent grant.

## Status

Design proposal. Implement only after the prerequisites are integrated and the existing product boundaries remain intact. No application or release change in this document.
