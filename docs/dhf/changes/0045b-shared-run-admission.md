# I045b — Shared Run admission (#173)

## Goal

Move the ordinary Run and parameter Apply to one isolated execution path. Preserve the existing workbench and exact model identity; never run agent-authored source in the native interpreter. This change continues I045 and I043.

## Initial implementation slice

Carry the existing immutable RunSource capture (including its restrictive origin and revision) to the shared worker instead of constructing a separate text input without origin. CLI file input remains unknown and is read once before any CAD request. Use the same capture for history. Reject known agent-origin input before native execution or parameter Apply pre-reads. No caller-supplied trusted flag or new trust classification.

This slice is deliberately incomplete: unknown input still uses the transitional existing native path. It must not be presented as I045b acceptance, and the Assistant remains disabled. Do not merge this draft as the completed change or enable a new agent grant. The remaining admission decision is to migrate unknown and agent input to the isolated evaluator, not to label unknown input trusted.

## Verification

- Exact captured bytes, filename, origin and revision survive editing, tab selection and closing the source.
- Run and Apply reject agent-origin input without any CAD request, even after local edits and saved-source changes.
- A missing or unreadable file and invalid source fail before parameter pre-read. CLI input is not a trusted-origin grant.
- Preserve the existing native local-model regression until an equivalent qualified common WASM path is available.
- Inspect the shared internal native child entrypoint separately: its direct invocation is not containment of an arbitrary external process.

Both platforms and real ordinary Run/Apply regression are required. The subsequent slices must embed the exact verified guest into the one executable, use existing worker/document/parameter/measurement ownership, enforce actual backend effects and qualify cancellation, uncertainty and publication. No native fallback for isolated input. I058 fixture results alone do not authorize production CAD.

## Shared guest preparation

Use the already qualified callback-enabled guest for both model validation and execution. Validation selects the existing validate_source export, links a deny-only callback, and returns bounded ModelValidation; any attempted callback is a sticky unavailable result even if Python catches it. The standalone zero-import validator stays unchanged and refuses callback-enabled modules. Verify valid, invalid, caught callback, recovery, then actual generic model execution on the same host object. This avoids embedding two large copies of RustPython/CBPF in the eventual application. No production embedding, command authority or native fallback is established by this slice.

## Portable guest delivery candidate

The product build now prepares the shared execution guest once using standard locked Cargo and embeds its exact bytes in the application. The existing source verification reuses that staged artifact instead of rebuilding it after the separate zero-import guest. The normal application still contains the transitional native interpreter during this migration. The existing prepared image must precompile the locked guest and Wasmtime dependencies; its independent qualification remains required. No runtime guest lookup or second delivered file is permitted. The local `--validate-model MODEL_FILE` entrypoint uses the embedded guest with no CAD authority, reports valid/invalid/unavailable and uses the existing bounded validation projection. The product test verifies exact embedded bytes and a relocated executable with no guest file. This is a draft delivery step; ordinary Run and external Assistant are not yet enabled for untrusted source.

## Ordinary Run and Apply migration

The explicit user Run (editor and CLI) and parameter Apply use the embedded execution guest. Retain the single existing connection worker and transfer ownership of its existing connection into the bounded callback state only for the synchronous evaluation, returning it before independent inspection. No second socket, second model interpreter, unsafe lifetime extension or per-model command sequence. Cache the compiled trusted guest on that worker; each evaluation still gets a fresh instance. Start the execution deadline after trusted module compilation and report total time separately. Keep known agent-origin input refused in this draft until the full effect/lifecycle review is complete. Unknown source never uses native fallback. The existing model-family policy is transitional, not a proof of arbitrary CAD effect isolation. All guest callbacks use explicit empty-folder scope and reject host authority fields before creating a document. The application owns publication and parameter Apply.

Verify real ordinary GUI Run, CLI, Apply, existing representative models and actual geometry with the same executable. Record the WASM engine explicitly in results. Preserve current validation diagnostics, parameter revisions, and previous documents. Retain the native test fixture entrypoint temporarily only until the linked fixture tests are migrated; remove it from the delivered application before acceptance. No external Assistant activation or production security claim.

The candidate removes the native child entrypoint and native interpreter feature from the product. Historical trusted native fixture implementation remains separately available in the execution library, not linked to the application. Migrate the existing linked reference cases to the exact embedded guest, including frozen imports, large source, Boolean/representative callbacks, invalid source, refusal, bounded infinite loop and recovery. The guest's configured fuel and 15 s deadline replace the former native child timeout; retain independent epoch interruption evidence. The control task verifies the real application route, not a synthetic callback fixture.

## Preserve normal output and staging

Guest stdout and stderr are captured in guest memory (4096 characters plus a truncation marker), returned separately from the design, and displayed through the existing Run diagnostic. No additional WASM import is introduced. Test normal output and truncation with the actual embedded guest. The host checks the diagnostic length and rejects malformed output. Failure traceback remains the existing guest exception output.

Restore the previous active SolidCraft document after creating the unsaved stage; recheck exact inventory and the unsaved target before guest callbacks and before successful activation. When Run begins on a start page with no active document, a new tab may remain visible. Never claim cleanup or rollback. The reviewed SolidCraft v0.57.0 [plugin external command classification](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/crates/engine/src/plugin.rs) identifies `assembly.propagate`, `component.links` and `inspect.where_used` as file effects; refuse them and the full `sketch.insert_*` family. Keep the existing document-local model command forwarding, not per-model expected sequences or parameter translation. This is a conservative correction to the transitional policy, not full backend containment. The backend command catalog's read/edit metadata alone does not classify external effects. Full lifecycle and effect qualification still blocks external Assistant activation.
