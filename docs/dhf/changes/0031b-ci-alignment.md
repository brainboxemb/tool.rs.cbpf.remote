# I031b — Align CI configuration with SCPF and CAD Catalog (#110)

## Purpose
The maintainer rejected the 154-line root ci.yml. SCPF main and CBPF catalog main use compact project settings (39 and 37 lines), discover modules from their own ci.yml and resolve watch/impact in the CI module. Remote had duplicated ownership and mixed commands with a detailed file-routing matrix.

## Change
Follow the existing repositories' module discovery, implicit module-directory watch and explicit external watch, self/full impact, and branch-bound build selection. Keep the existing Remote packages and workflow; no new module or framework. Root ci.yml retains branches, roots, runtime/dependency pins, runner settings and repository-wide qualification defaults. Cargo commands and dependency verification belong to existing build and verification code. Discover owned tasks from module metadata; execution order and prerequisites remain in the CI implementation.

Remote has a Rust application and two independently testable Rust crates instead of catalog models. Select by responsibility: application, GUI, CAD execution, independent transport and model-execution crates, tooling and documentation. Use broad source directories rather than enumerate every implementation file. Test-only paths retain isolated checks. For new source in a known responsibility, use its existing gate. Unknown paths or unavailable evidence retain full product scope. For GUI and CAD production source, broaden narrow legacy exceptions where necessary; the affected component is already tested by the existing build and native fixture. Do not select independent libraries or performance checks for ordinary GUI edits. Windows-specific files, embedded engine, dependency and verification changes retain both-platform requirements. The existing native test command and pins remain unchanged.

## Acceptance
Compare old/new task and platform scope for every tracked path and representative hypothetical paths using the old DEV config at e500d054. No dropped required tasks, platforms or tooling tests. Document any deliberate widening, and retain docs-only, branch validation, stale selection and full promotion tests. Verify module ownership and watch rules. Run existing Python and real Linux/Windows product qualification, including all independent checks, without changing application code, workflow architecture, cache, image inputs or delivered ZIP. Report timings and scope differences separately.

References: [SCPF CI](https://github.com/brainboxemb/lib.py.solidcraft.forge/blob/main/ci.yml), [SCPF discovery](https://github.com/brainboxemb/lib.py.solidcraft.forge/blob/main/modules/ci/src/cad_library_ci/items.py), [catalog CI](https://github.com/brainboxemb/2026-011-04.cad.cbpf.catalog/blob/main/ci.yml), [catalog selection](https://github.com/brainboxemb/2026-011-04.cad.cbpf.catalog/blob/main/modules/ci/src/cad_model_ci/selection.py).

## Status
Design recorded before implementation. Qualification pending.
