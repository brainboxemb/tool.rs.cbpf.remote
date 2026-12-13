# I092 — MIT license and Standard release checkpoint (#249)

## Goal

License Remote source consistently with CBPF and prepare a current Standard executable for maintainer testing. Promote tested DEV source to MAIN at the requested checkpoint without waiting for the isolated product.

## Scope

- Add the MIT license at the repository root and declare MIT in the Remote-owned Cargo package metadata. Preserve the existing Forge CAD Remote and SolidCraft notices unchanged. The root license applies to Remote-owned code, not to third-party dependencies under their own licenses.
- Record this change in the history and explain source licensing in README. Keep executable distribution rights separate; check the pinned CBPF, RustPython, linked dependencies and bundled resources and include required notices before public binary publication.
- Use existing CI and artifacts. Open a DEV to MAIN promotion PR after the license change passes and is merged. Require all checks selected by the current permanent promotion policy. No changes to the execution engine, source admission, test expectations or build architecture.
- Provide the maintainer a link to the most recent passing Windows Standard CI artifact and record its exact source and workflow. Treat it as a development test build, not a fully accepted public release. The known ordinary project workflow acceptance (#195, #224) remains open.

## Acceptance

1. Root LICENSE contains the full MIT terms with a Remote contributors copyright notice. Existing third-party notices remain unchanged; Rust package metadata identifies MIT.
2. Existing CI passes for the exact license change; Standard and engine scope remain separate. No runtime source changes.
3. MAIN promotion passes its existing full verification policy before merge; record exact DEV and MAIN commits and CI outcomes.
4. Identify a non-expired Windows Standard artifact from a successful run, with its source revision and existing executable-specific evidence. No claim of manual acceptance, completed isolated app or public redistribution clearance.
