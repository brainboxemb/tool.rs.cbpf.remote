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
