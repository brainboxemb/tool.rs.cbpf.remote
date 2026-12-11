# I052 — Import-free CBPF WASM validation (#153)

## Goal

Establish the first actual independent WASM model-source boundary in this repository. Implement I043, not a second modeling language. Validate the real pinned CBPF source using RustPython and return ModelIR without CAD authority.

## Implementation and limits

Compile a guest crate in the existing Cargo workspace for wasm32-unknown-unknown, using the existing RustPython revision, actual pinned CBPF, frozen stdlib, no host_env/stdio/wasmbind and unsupported guest entropy. The separate target requires a guest crate; the host remains in model-execution, behind an explicit validation feature until integrated. Use Wasmtime 48.0.10 with Cranelift/runtime/std (approved I043); no Forge Runtime dependency, WASI, filesystem or other imported functions. The old runtime provides evidence of the compiler target/settings and upstream APIs only.

Use a minimal one-shot source buffer ABI: reserve exact byte length (128 KiB maximum); host copies UTF-8 bytes; guest runs one model with host-generated nonzero hash seed, imports actual frozen CBPF, calls Forge.load_model and serializes ModelIR. Result is bounded to 2 MiB. No user-supplied module or host capabilities. The host checks empty import table, exact memory range, result type, fresh store/instance, 256 MiB memory, one instance/table/memory, 16 MiB Wasm stack, 10 billion fuel and 15 s epoch deadline. A progress word records actual initialization/import completion so a trap before source execution cannot pass the resource test. These are first qualification limits, not permanent product tuning. Compilation of the trusted guest is measured separately. No CAD callbacks in this stage. No external agent containment yet; I051 keeps Assistant unavailable. Do not route any untrusted model to native execution.

## Verification

- Actual locked guest build; record SHA256, size and toolchain, zero imports verified by Wasmtime, no host objects.
- Exact ModelIR against pinned reference Box and Cylinder examples and dynamic round plate (diameter 40 mm, height 5 mm); no invented geometry observation.
- Syntax and runtime invalid source rejected; source/result bounds checked; denied guest file read/write, network/process/host secrets; inspect independent marker files outside guest.
- Fuel/epoch termination after actual CBPF import; resource exhaustion cannot return a successful model. A fresh valid run follows failure.
- Existing native execution and product qualification remain separate. Linux first; later Windows, embedded guest identity, document binding, validation cancellation and CAD host capability are separate gates.

## Temporary qualification route

The local tool environment has neither Cargo nor network access to acquire Rust. Use one temporary exact-branch CI lock-resolution operation with ordinary Cargo --workspace, retain generated Cargo.lock as evidence, then remove the bootstrap and qualify the committed lock. This operation is not permanent infrastructure or evidence of locked acceptance. No extra delivered executable or guest file is required by the target product; this stage uses a test-only guest artifact.

The first actual zero-import guest compiled but failed during CBPF import because frozen contextlib eagerly imports os. The guest overlays the four exact-blob, previously qualified portable stdlib edits (contextlib, inspect, tokenize, fnmatch) from the earlier Forge runtime, without changing CBPF or adding host functions. Build script checks source hashes and unique anchors; this is a build-time source preparation, not a runtime dependency or an OS shim. Further compatibility is subject to the actual import/IR/denial tests.

## Permanent qualification

Remove the temporary branch-specific scope. The existing cbpf-source task also builds the pinned guest with Cargo --locked and runs the Wasmtime validation checks. Guest changes and actual WASM tests select this task through the normal resolver. The ordinary execution task remains independent. Delete stale WASM evidence before each run and require the actual validation evidence to match the built guest size. No new task or workflow. The dependency-only Docker recipe includes the new workspace manifest and an unbuilt dummy guest target; it does not install or compile a WASM toolchain. The existing image pin remains subject to exact input matching. Both-platform qualification remains required for integration.

The final candidate also checks runtime diagnostics, empty and NUL source refusal, interpreter state reset, oversized serialized output and allocation above the store limit. The environment probe does not supply the host marker to the guest. Record the observed resource trap; a fuel trap alone does not independently prove epoch interruption.

The Windows Cargo Git checkout may convert upstream Python files to CRLF. Canonicalize only CRLF to LF before checking the pinned Git blob and applying the exact edits. Do not use Git content filters or accept a different canonical blob. I052-04 records the independently reproduced mismatch.
