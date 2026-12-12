# Development instructions

Read [the product purpose and architecture baseline](docs/architecture/product.md), [the plan](docs/plan.md), [build instructions](docs/build.md) and the current change before editing code.

## Product direction and design review

- The product is a CBPF CAD model workbench, not an interpreter experiment or build benchmark. Use the previous Remote workbench as the functional and visual reference. Review existing usable code before redesigning any interface.
- The maintainer requires one self-contained executable. Do not introduce a separate delivered worker, runtime directory or external interpreter.
- Distinguish requirements from proposed implementation choices. Review changes to product behavior, component boundaries or distribution architecture before implementing them. Green CI does not approve an architecture.
- Keep architecture, change documents, verification evidence and session reports separate. Do not present an iteration report as an executable-specific test report.

## Work independently

- Work in small, testable changes. Use an issue and a short-lived branch from dev. Write the change before implementation.
- When the maintainer asks for a work session, continue useful work for the requested period where the session allows. Do not stop at a commit, a CI launch, or a successful test. Read the results, fix failures, and finish the integration. While CI runs, work on independent tasks that do not change the running build.
- After a PR with passing tests is merged, start the next independent change from dev. Track the DEV build separately. If DEV fails, inspect the failure promptly and block dependent merges until repaired. Do not stop development just to wait for DEV CI.
- Do not ask for approval again for work already agreed. Stop for a real design decision, missing access, manual acceptance, or a session limit. State the reason. Do not promise background work, pad time, or count unattended CI as active development.
- Merge changes with passing tests into dev by squash. Promote dev to main at agreed checkpoints. Do not merge a failed build or claim a test passed without evidence.

## Independent model execution

- Maintainer decision 2026-12-11: develop and release the ordinary trusted-local Remote (Track A) independently of the isolated WASM execution (Track B). Use the existing embedded RustPython for A; A must build, test and release without Wasmtime or guest builds. B must be independently buildable/testable without the GUI; later test the isolated product variant using the same workbench and application commands. One repository/workspace and one executable per variant. Both variants may have independent releases (maintainer clarification 17:43 UTC). Separate build jobs, test results, artifacts and release decisions; do not make either build or release wait for the other unless a shared requirement fails. Do not duplicate application logic or introduce a third runtime. See [Verification Specification](docs/verification.md). Track B failures do not block Track A unless they affect a shared requirement. The existing resolver remains in force until the new selection is implemented and verified. Preserve provenance/admission and never run agent-originated or unknown-provenance code in A. The eventual common WASM path remains a later integration target, not a prerequisite for a trusted-local release.

- Maintainer decision 2026-12-10: [I043](docs/dhf/changes/0043-sandbox-document-interface.md) requires all agent model execution to be sandboxed, with one eventual WASM execution path for human and agent. Wasmtime is permitted for this independent implementation; do not reinstate the old Forge Runtime dependency. One executable remains mandatory.
- Agents work through a scoped document interface, not arbitrary terminal, filesystem, network or CAD tools. A grant covers routine edits, validation, isolated Run and inspection of a working document; publication and external effects stay under user control. Never run agent-originated source in the trusted native path, including after approval. Keep autonomous execution unavailable until model sandbox, host CAD scope and external agent containment are verified. Existing trusted-local execution is transitional, not a sandbox.

Forge Runtime is reference material only. Do not depend on it directly or transitively, or copy its host, guest, ABI or artifact acquisition as the default. Follow [I013](docs/dhf/changes/0013-independent-execution.md). Justify new dependencies against measured requirements; keep execution independent of UI and SolidCraft. Historical test evidence is not acceptance of the withdrawn architecture.

## Keep the build simple

- One repository, one Cargo workspace and one lockfile. Use ordinary Rust modules. Add a dependency only when a specific requirement needs it.
- Follow the CBPF/Forge repository convention: generic GitHub workflow, root ci.yml for permanent build settings, root build.yml for exact temporary-branch module/task selection. Ignore stale selections; DEV runs required changed-path checks, stable promotions run complete checks for affected tracks on both platforms; shared or unknown changes select both. Manual release checks select a track independently. Performance is explicit. Keep separate modules/build, modules/verification and modules/ci, using cbpf_remote_build, cbpf_remote_verification and cbpf_remote_ci. Discover each module's ci.yml using the SCPF/catalog watch and impact convention; keep its task ownership there. Keep Cargo commands and dependency checks in their owning Python functions, not root YAML. Classify source by existing responsibility; no central per-file policy matrix. Focused work is not full release testing. Follow docs/architecture/build-ci.md for selection and integration rules. Put build and test code in Python modules under modules/ with pyproject.toml, src and tests. Run hosted tooling directly from source via PYTHONPATH; do not build internal wheels for ordinary checks. No standalone scripts, scripts directory, shell or PowerShell build scripts. Use python -m to run modules. Do not copy the legacy controller.
- Develop with Linux and TCP stubs first. Select real SolidCraft checks to prove geometry; add Windows when the change or integration acceptance needs it. Never claim real desktop evidence from stubs. Use standard Cargo with --locked. Start with the simplest CI that runs the actual executable and tests. Do not add a build framework, custom cache or container merely because it might help.
- Prioritize incremental builds, reuse of unchanged libraries, targeted tests and normal CI feedback. Cold build is a reference, not the primary optimization goal. Keep source organized by responsibility in module directories as it grows; do not create empty scaffolding. Measure before optimizing. Keep full release tests separate from routine development feedback when the difference matters.
- Report measured build, test, executable check, setup, artifact upload and total job time separately. Run deliberate warm/source-edit measurements only when the performance task is required or requested. Measure a source-edit rebuild when relevant. Record runner, toolchain, cache state, exact commit and build link. Compare like with like.

## Design history and reports

- Keep numbered changes in [docs/dhf/changes](docs/dhf/changes/README.md). Describe the purpose, scope, implementation and measurable acceptance criteria. Record changes to the agreed design.
- Keep a separate report for every work session in [docs/dhf/reports](docs/dhf/reports/README.md), even if the integration is incomplete. Use the integration ID and a session number. Include actual changes, exact test results, build performance, failures, retries, open items and next work.
- Record requested duration, observed UTC start/end, measured active time or unknown, and any shortfall and reason. Never invent timing or explain a shortfall without evidence.
- State the goal first in every change. Separate command inputs, expected output, failure behavior, test method and acceptance criteria. Record timings as results, not acceptance criteria unless a limit is specified.
- Finish the integration report after the merge, recording the dev commit and its actual CI result. A report-only commit on dev is allowed for this purpose; it must not change code, tests or build settings. Link earlier session reports instead of rewriting their history.
- If a session ends before a report can be committed, record the same facts in the issue and put them in the DHF at the next integration.

## Writing style

- Use plain terms: build, test, verification, test results and release acceptance. Do not use the term `qualification` or related forms in new documentation, reports, issues or status updates (maintainer decision 2026-12-11 17:44 UTC). Keep historical records unchanged; do not rename existing code or interfaces solely for wording.

Use plain engineering English in code, comments, commits, issues and documentation. Say what the software does, why a change is needed, how to test it and what was measured. Use short sentences and concrete names. Avoid marketing language, invented abstractions, vague architecture jargon and repeated status prose. Prefer "build", "test", "check", "file" and "function" to elaborate terms. Use technical terms only where they describe an actual mechanism. Do not hide a failed or missing check behind a positive summary.
