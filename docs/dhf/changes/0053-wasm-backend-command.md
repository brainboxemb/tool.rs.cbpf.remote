# I053 — CBPF backend commands from WASM (#155)

## Goal

Run the actual pinned CBPF SolidCraftBackend with its EmbeddedConnector inside WASM. Observe the first backend command at a bounded host boundary, without granting access to SolidCraft. Preserve I052 zero-import validation.

## Change

Use the existing model-guest crate with a test-only execution feature and one import, remote.command. A single JSON request carries a command name, serialized arguments and the guest's loading/execution phase. The import receives request offset/length and response offset/capacity; the host checks both ranges, overlap, encoding, exact envelope, result bounds, deadline, and a single expected fixture command. The only handler in this step returns the pinned upstream connector fixture response. No network, file, process or CAD capability. The guest uses a native RustPython module to call the import through CBPF's existing EmbeddedConnector. The Rust guest marks the phase only after loading; it is not host authorization. The host rejects a callback during loading and remembers any refusal even if Python catches it. The exact import set and signature must be checked, and the zero-import validator must continue refusing this guest. Use fresh instance and existing resource limits. No production feature or public generic host callback API.

## Verification

- Build actual locked guest with execution-test feature; one exact function import; no WASI. Compare the observed Box command and result with the pinned absolute_box connector fixture and existing CPython fixture test.
- Invalid model: no dispatch. Direct attempted host command during source load: refused and sticky, even if caught. Unexpected or repeated command: refused. Host refusal and successful next execution on a new instance.
- All existing I052 zero-import tests remain required. Test handler has no CAD authority; no geometry or actual SolidCraft isolation claim. Keep the existing cbpf-source task, without branch exceptions.

## Limits and next step

This is a test of CBPF backend integration, not the production sandbox or the final single-executable packaging. A real CAD grant requires independent host ownership of scope, cancellation and staging; never grant it based on the guest phase alone. The Assistant remains disabled. No native-path changes.

Also prove epoch interruption independently of fuel using the actual zero-import guest, a high fuel budget, and a deadline longer than the observed successful model load. Check progress=2, Interrupt and fresh valid recovery. Test invalid callback offsets, lengths, overlap and oversized fixture replies. These remain ordinary test-only checks.

The existing dependency-only Docker recipe also needs the empty explicitly declared wasm_execution_probe test target before Cargo parses the manifests, as established by I052a. Do not copy real test source or enable the WASM feature in that image.
