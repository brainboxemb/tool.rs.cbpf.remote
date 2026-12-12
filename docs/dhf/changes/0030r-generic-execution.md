# I030r — Restore generic CBPF model execution

## Purpose

Correct the rejected operation-by-operation implementation in I030. Remote runs the actual CBPF library. It is not a second CAD API implementation. I030a/I030b are superseded by this change; their evidence remains historical.

## Responsibility

CBPF owns model discovery, parameter semantics, geometry translation, command parameters and feature/body results. SolidCraft validates and executes the command. Remote owns source revision, connection, cancellation, bounded callback transport, new-document lifecycle and presentation.

The embedded connector already forwards a command name plus JSON arguments and accepts a JSON object. Preserve these values without rewriting dimensions, operations, targets or expressions. Remove the per-primitive dispatch and the assumption that every callback returns a body list. A sketch-only result is valid with an empty body inventory; final inspection checks the observed inventory, not an expected geometry recipe.

Keep a host-owned boundary for document lifecycle and application/global actions. Model commands must have an explicit new document target, not a document selector supplied by the script. Authorize document-local modeling command families, not individual modeling operations; deny file/document lifecycle, UI/settings/plugins and external file actions. This is a trusted-local-source workbench, not a security sandbox; the server must enforce document scope. Unknown commands within a model family are resolved/refused by SolidCraft rather than by a Remote geometry table. The precise host scope needs qualification against the pinned SolidCraft 0.57.0 protocol. Do not copy Forge Runtime's experimental geometry policy or introduce a generated geometry allowlist.

The old experiment also limits model execution to eight callbacks and 4096 bytes per callback. Both are incompatible with real models: the SolidCraft transport already accepts replies up to 1 MiB. Replace the callback count limit with the existing overall time budget and a 64 MiB total incoming-frame budget, retain sequential request identity, use 2 MiB maximum per frame (including the protocol envelope), and a bounded reader queue. Test more than eight round trips and a 64 KiB reply as well as over-limit frames, malformed objects and deadline handling. The normal small diagnostic-output limit remains separate.

Retain the existing lazy document creation, distinct empty target, source/previous-document preservation, timeout/cancellation and no write retries. Before any attempt to create a document, failure must report that no CAD document was created. If creation was attempted, report the possibility of a partial tab even if its identity is not known. Use CBPF's structured error information where available; do not invent source positions.

## Acceptance

- Representative unchanged upstream CBPF models: parameter_box, sketch_plate and independent_bodies. Verify actual model callback transport and document preservation; no Remote geometry implementation changes per example. Retain the prior basic integration regressions.
- Exact callback counts apply to the pinned connector fixtures. Actual desktop callbacks may differ when the real CAD result requires extra inspection. Record actual counts and test the resulting document; do not make real execution match a scripted fixture count.
- A non-body callback reply (parameter or sketch) is accepted unchanged. Geometry-specific arguments and body names are not interpreted by Remote.
- The host refuses lifecycle/global/file requests and attempted document selector overrides before transport. Verify explicit document target on each callback and exact arguments/reply, cancellation and no retry, invalid source without tab creation, and known/unknown target failure text.
- Reproduce the maintainer's pasted FlexBenchDog as a standalone integration fixture. Its component definition is the unchanged historical catalog source at afde15458fc40f51ca65c670eb69bdeb3c59eb61, models/components/flex_bench_dog/cbpf/flex_bench_dog.py; append only the explicit model = FlexBenchDog() entry used by the maintainer. Check successful execution with more than eight callbacks, one closed solid, the catalog's independent nominal envelope ±11, ±11, ±20 mm and volume 11711.40681062187 mm³ (catalog tolerances 0.0001 mm and 0.05 mm³). No separate operation implementation or repeated parameter-change qualification. A model/backend error must remain visible; do not change the supplied source to pass.
- Linux and Windows full qualification and actual SolidCraft, with the same single executable. No additional runtime, dependency, GUI redesign or geometry-specific expansion. Windows cache regression #96 must be separately verified before continuing feature expansion.
- Source-only and sketch-only results are distinct; a model with no callbacks is not presented as a CAD document. The test report distinguishes verified examples from general compatibility.

## Status

Issue #97. PR #100 merged after full Linux and Windows qualification, including the maintainer's standalone FlexBenchDog. Permanent DEV qualification is tracked in the work reports. The current document-family boundary still requires review for configuration, rule libraries and drawings; it must not become a per-operation CAD dispatch.
