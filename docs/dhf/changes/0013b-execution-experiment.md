# I013b — First independent execution experiment (#33)

## Goal

Establish whether a small independent execution library can run trusted Python fixtures with bounded output, distinct failures and measurable cost. This is a feasibility experiment, not selection of the product interpreter or sandbox.

## Source audit

The old Runtime source at dbab968bc8585b8cf6a42dfb6933fabbd8b1f797 was inspected: host and guest manifests, host_core.rs, source_input.rs, python/_forge_runtime/runner.py and output.py. The host requires Wasmtime; the guest requires RustPython VM, stdlib and parser stack. Host preparation compiles a module; each run creates a fresh store with fuel and epoch deadline. The watchdog does not interrupt native blocking callbacks. The guest uses a 64 KiB source cap. The Python runner delegates model loading/execution to CBPF and captures logs. Preserve the lessons (state separation, bounds, diagnostics, native command ownership), not these implementation mechanisms or exact limit values.

CBPF main inspected at 33d2667656c3085e1ab69216c385e9b27f75246b: pyproject declares Python >=3.12 and no Python package dependencies. Forge.load_model accepts trusted source and returns ModelIR; Forge.execute is a separate operation. SolidCraftBackend accepts EmbeddedConnector, whose interface is a callable receiving a native command name and JSON arguments and returning a JSON object string. This is the existing CBPF modeling interface, not the Runtime ABI. The first experiment requires neither a native CAD backend nor a WASM guest.

I010's fixed reference waits before reading pipes and expressly excludes arbitrary output/descendants. Its verified arithmetic startup measurements remain useful; do not copy it as a product runner. I012a's independent control crate has only serde_json and ten transport tests; review that separately against the recovered direct-control regression. Its editor has no engine import but the core coordination and workspace verification contain old Runtime coupling. Do not copy the stacked implementation.

## Candidate choice and limits

Use an explicitly selected installed CPython 3.12 interpreter for the first experiment. It is an available reference and can execute the actual CBPF language without a new Rust interpreter or engine. Compare the same fixed workload with I010. No commitment to installed Python for distribution; embedding and isolation alternatives remain open.

One local workspace member crates/model-execution, no dependency on the app, UI, CAD control, old Runtime, WASM or RustPython. Use std::process and std::thread; serde_json (already a workspace package identity) is the only proposed external dependency, for reliable structured result validation. No interpreter download, persistent worker, RPC, plugin framework or guest acquisition. One Cargo-generated workspace lock. A package-specific build/test must not compile eframe or the app.

## Minimal execution contract (I013c)

Input: explicit interpreter path, source string (fixed test fixtures, max 4096 UTF-8 bytes, no NUL), positive timeout. Output: JSON object and elapsed time, or a typed failure with bounded diagnostic. The process uses Python -I -S -B and a tiny trusted wrapper that compiles then executes the source in a fresh namespace; the fixed fixture sets result. Wrapper distinguishes compile error, execution error and missing/non-serializable result with explicit exit status. Model prints go to diagnostics, not the result channel. Host validates stdout as one JSON object; malformed or trailing output fails. This fixture convention is not an application model API or security boundary.

Read stdout and stderr concurrently, independently bounded at 4096 bytes each for this experiment. Stop a direct child on quota excess or deadline, reap it, join readers, and reject output after failure. Verify overflow even if the child has already exited. Handle missing interpreter and I/O failures. No retries. These tests are controlled fixed scripts that never spawn descendants. Do not expose this experiment to the editor or arbitrary source; arbitrary descendant cleanup, OS sandbox, filesystem, network and permissions are later designs. Do not claim Python flags isolate user code.

## Acceptance

| Test | Expected |
| --- | --- |
| Arithmetic result | Exactly dimensions [20,30,40] and volume 24000 |
| Syntax/runtime failures | Distinct outcomes, bounded diagnostics, no successful result |
| State reset | Second run cannot see global assigned by first |
| Recovery | Valid source after error, quota or deadline succeeds |
| Missing interpreter | Explicit startup error |
| Timeout | Fixed 30 s sleep, 100 ms deadline, child stopped and reaped; record actual elapsed |
| Output | More than 4096 bytes on either stream fails; malformed result or trailing data fails |
| Input | Reject zero timeout, >4096-byte or NUL source before launch |
| Build | Standalone package builds/tests without app, eframe or CAD; inspect actual dependency graph |
| Measurement | Separate cold build, warm unchanged, source edit, library/test artifact size, first and repeated launch; runner, Rust/Python versions, cache state and commands recorded |

First focused Linux test; Windows compatibility before integrating this candidate into a product. Use standard Cargo, no hand-written lock, no permanent build framework. If local Cargo is unavailable, obtain a one-time generated lock and independent test evidence in hosted draft scope; remove any bootstrap-only workflow before integration. Distinguish that experiment from the required full regression. Keep root default build free of execution until separately approved. The current CI assumes all tasks depend on the app build; do not add a new product task just to make this first experiment run. Assess package-specific selection after the package exists and measure the actual benefit.

After the experiment: prove real CBPF source load and ModelIR output with the exact selected CBPF revision. Only after that, investigate the smallest command callback contract with a synthetic handler. Do not attach real SolidCraft or the editor during this step.

## Not in scope

Production execution technology, untrusted execution, sandbox claims, distribution, CAD callbacks, GUI, editor, parameters, or importing the old Runtime.
