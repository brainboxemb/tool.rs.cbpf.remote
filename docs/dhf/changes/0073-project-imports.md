# I073 — Project imports in the ordinary Remote (#195)

## Goal

Restore normal project Run and Apply using the existing CBPF Forge.set_import_paths API (already present in pinned S125). Do not implement another Python import resolver or depend on the old Runtime or WASM engine. Keep the existing proj.yml format and workbench.

## Scope

Standard trusted-local workflow only. Resolve relative directory patterns against proj.yml, using the ordered glob expansion and flat Python import semantics of CBPF itself. The selected Explorer root is the allowed workspace; without an Explorer root the project directory is the boundary. Reject paths outside that root and symlinked helper files. Snapshot the regular Python helpers into temporary private directories in lookup order, using the open editor buffer if present. Reject known agent-origin buffers and bound the file count and bytes. Use CBPF's existing import path API again on the snapshot. No new interpreter, third runtime, custom import hook or dependency.

The entry source remains the existing immutable editor capture. Record a digest of the project configuration, resolved directories and exact helper bytes, without publishing helper contents. Apply must match that digest before model callbacks; a changed project requires a new Run. Preserve other tabs, original files and CAD documents. The worker's existing timeout and cleanup remain in force. A failed import must not create CAD geometry.

This does not make the native interpreter a sandbox or extend MCP/Assistant execution authority. No arbitrary client code is accepted. Existing trusted-local source admission still needs the explicit Standard policy review recorded in I045/I071; this candidate is not a release approval. The secure variant must independently enforce its stronger input and host isolation rules.

## Tests

- Exact ordinary linked executable: a small trusted helper imported through a relative glob; compare the actual CBPF callback with the existing Box fixture. Verify ordered search, unsaved buffer selection, changed helper digest refusal before any CAD callback, missing directory and out-of-workspace refusal, and untouched source bytes.
- GUI project smoke: retain independent source tabs and descriptor save/refresh; capture the actual configured project input, reject Run from a non-entry tab; test entry capture with unsaved edits.
- Actual SolidCraft: import a fixed local helper to create the known box, independently verify geometry and stable parameters. Use the existing application worker and test report; do not launch the standalone WASM tests for this Standard workflow.
- Actual project-specific repeated Apply: reuse the existing parameter_box GUI workflow with a configured local helper; verify 56980, 70520 and 68000 mm³ in three distinct documents, all five parameters independently, identical helper fingerprint, unchanged entry/helper/descriptor and earlier documents. This is a fixed benign test fixture, not admission of arbitrary unknown source.
- Run the exact catalog Bolted Flange fixture through a temporary Remote proj.yml (entry model.py, no additional imports). Reuse the standalone CAD-013 geometry, all eight parameter values and units, and stable-revision checks; require unchanged descriptor/source, valid project fingerprint and preserved previous CAD documents (CAD-016). The catalog does not contain a checked-in proj.yml; this verifies a fixed descriptor, not the maintainer's local project file.
- Existing direct Run/Apply and source origin checks remain required. No test claim until actual results.

## Status

Candidate implementation. The exact Standard admission policy and real product acceptance remain open. No release.

### Reconciliation with I078/I079
Reuse the expanded ordinary GUI fixture for the project as well. Independently verify the fourth document (new Run uses original source defaults), unchanged project fingerprint across all four documents and both read-only MCP observations. Retain all preceding Apply, source/helper and CAD preservation checks. No change to source admission or execution authority.
