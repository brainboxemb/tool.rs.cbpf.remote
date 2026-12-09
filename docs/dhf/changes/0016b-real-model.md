# I016b — Run a trusted CBPF source file in SolidCraft (#42)

## Goal

Replace the synthetic Rust handler from I016a with actual SolidCraft control in the existing worker. Expose one minimal trusted local CLI action. No hardcoded dimensions or coordinates in application logic. The first supported native operation is independent new solid.box; other native commands must fail explicitly until qualified.

## Architecture and contract

The execution crate owns a source-first run_model function, the existing Python EmbeddedConnector adapter, and process/protocol. It does not own CAD transport, token, or document lifecycle. The application adds a model_run directory, which owns operation support, a fresh target document and measurement of the actual result. The connection worker remains sole socket owner; the CLI calls it through a command/event. Move the growing connection module and its tests to their own directory. Keep GUI behavior and direct test-box verification unchanged for now. No new external dependency or cache framework; the root app now depends on the existing execution crate, sharing serde_json. The single Cargo.lock gains only that local dependency edge; --locked must verify it.

CLI: --run-model PORT TOKEN_FILE PYTHON CBPF_CHECKOUT MODEL_FILE. Explicit trusted CPython and CBPF source path; no installer, sandbox, arbitrary workspace imports or product interpreter selection. The fixture's combined source/wrapper limits remain unchanged. The model is loaded before any CAD document is created. On the first accepted native command, enumerate document IDs, create a new unsaved tab, reject reused or unsafe IDs, and check it is empty. The application supplies the target, not the model. Allow only new solid.box with the expected native parameter keys; no document/file commands or implicit fallback. Other parameters are validated by CBPF/native engine rather than inventing a second geometry API. Forward actual native request and native reply; preserve request-delivery uncertainty in errors. On failure stop, no retry or automatic deletion of a partial tab. On success independently inspect the new document, activate it, and verify original document IDs remain. Return actual Design result, raw measurement, target, callback count and measured durations; no duplicated dimensions/volume.

## Verification

- Rust stub tests prove fresh target, refusal/unknown operation before any write, invalid source without tab, no fallback after invalid document ID or uncertain write. Existing connection and direct-box tests remain.
- Existing control verification starts the real SolidCraft desktop and seeds original geometry. In addition to existing checks, execute the actual qualified absolute_box source through the new CLI, with real native response. Independent reference client verifies one closed body, bbox [-30,-20,20] to [30,20,30], 24000 mm³, observed identity, original geometry/revision and new unsaved active tab. Invalid/unsupported source must not mutate any existing document or create a tab. No synthetic evidence substitutes for this check.
- The explicit pinned source checkout is acquired once per CI invocation when cbpf-source or control requires it; no acquisition on ordinary transport/execution-only checks. Reuse existing CI tasks. Validate both operating systems. Record model load, actual CAD command, total latency and incremental application build; cold is reference only.

I016a passed PR 48321160070 on both platforms. Real native request and upstream fixture response passed independently; no CAD claim from that result. I016b is the first actual model execution milestone. Do not remove the old direct test box or add editor UI in this change.
