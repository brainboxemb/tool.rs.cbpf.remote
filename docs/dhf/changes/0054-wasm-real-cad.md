# I054 — Actual SolidCraft geometry from WASM (#159)

## Goal

Exercise the pinned CBPF backend in the WASM guest against the real SolidCraft verification desktop. This is the first live host response to the guest, not a production command capability or an agent grant.

## Change

Extend the I053 fixed-command probe with an explicitly test-only one-shot handler. It receives only the exact expected command and bounded arguments after the existing buffer, phase, count and deadline checks. No generic production callback API. The handler uses the existing Rust control connection and creates a fresh unsaved staging document only after an admitted command. Restore the prior active document before sending the command to the background staging document. Keep the token, document identifier and deadline in the host. Do not copy CBPF translation or start a second desktop. Run within the existing isolated verification desktop; its lifecycle owns cleanup of these test-only documents.

## Verification

- Use the actual pinned absolute_box and cylinder_z source and connector request fixtures. Also check a 40 mm diameter, 5 mm thick plate with a fixed expected request derived from the cylinder fixture. Independently measure bounding boxes and volumes; the actual SolidCraft response, not the synthetic fixture response, returns to CBPF.
- Snapshot all pre-existing document revisions and measurements. After each successful Run, confirm unchanged originals, exactly one new unsaved staging document, and unchanged active document.
- Invalid source and premature callback refusal: no dispatch or new CAD document. Repeat a callback after its first successful write: host refuses the second request, reports overall failure, never publishes, and original documents remain unchanged. The partial test-only staging tab remains quarantined in the isolated verification desktop until its teardown.
- Run the live check when both existing cbpf-source and control tasks are selected, with the exact current verified execution guest digest. Ordinary control-only checks remain unchanged. Feature is not enabled in the delivered executable or ordinary application tests. Both platforms before integration.

## Limits

This tests only known fixed fixture requests in a disposable verification desktop. It is not proof of arbitrary production CAD command isolation, cancellation of a running backend call, or external agent containment. The latter remain explicit I043 gates; Assistant stays disabled. No new dependency, workflow, runtime or distribution artifact.

The live test is compiled before the verification desktop starts; the existing desktop fixture then invokes the warm test command. The independent Python reference client compares each real measurement with the Rust test result. Missing current execution-probe evidence blocks this check while native CAD checks continue. Guest code and host WASM implementation changes select the live CAD check; ordinary GUI-only changes do not acquire a WASM guest.

## Qualification build correction

The first Linux live CAD fixture passed. The Windows job was cancelled at its 20-minute limit during compilation of the feature-enabled application test; the first Linux combined-feature build alone took 322 seconds. The live test does not require the GUI or the native interpreter. Move it to the existing execution crate as an explicitly feature-gated integration test, using the existing control crate as a development-only workspace dependency. Update only that local package edge in the lockfile. Do not enable the live fixture feature on the application or change its production dependency graph. The library graph check continues to exclude development dependencies. Keep all geometry, identity, negative checks and existing desktop lifetime unchanged. Measure the separate test build and warm run before claiming any speed improvement.

## Scope adoption

The standalone fixture passed on both platforms. Integrate with I055 and I057: only the fixed, admitted guest command uses `Connection::execute_scoped_request`, with a host-owned staging identity, explicit empty folder lists and no following the active design. Lifecycle operations and independent inspection stay host-only. Require the explicit scope evidence before accepting the fixture result. I055 independently verifies actual folder/document refusal. The backend recovery exception, unsaved-document ownership, generic command effects, cancellation and staging cleanup remain separate gates. No production authorization is enabled.
