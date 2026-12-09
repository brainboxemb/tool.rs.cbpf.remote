# Development instructions

Read [the plan](docs/plan.md), [build instructions](docs/build.md) and the current change before editing code.

## Work independently

- Work in small, testable changes. Use an issue and a short-lived branch from dev. Write the change before implementation.
- When the maintainer asks for a work session, continue useful work for the requested period where the session allows. Do not stop at a commit, a CI launch, or a successful test. Read the results, fix failures, and finish the integration. While CI runs, work on independent tasks that do not change the running build.
- After a qualified PR is merged, start the next independent change from dev. Track the DEV build separately. If DEV fails, inspect the failure promptly and block dependent merges until repaired. Do not stop development just to wait for DEV CI.
- Do not ask for approval again for work already agreed. Stop for a real design decision, missing access, manual acceptance, or a session limit. State the reason. Do not promise background work, pad time, or count unattended CI as active development.
- Merge qualified changes into dev by squash. Promote dev to main at agreed checkpoints. Do not merge a failed build or claim a test passed without evidence.

## Keep the build simple

- One repository, one Cargo workspace and one lockfile. Use meaningful independent Rust library crates with enforced dependency direction. Add a dependency only when a specific requirement needs it.
- Follow the CBPF/Forge repository convention: generic GitHub workflow, root ci.yml for permanent build settings, root build.yml for exact temporary-branch module/task selection. Ignore stale selections; DEV runs required changed-path checks, stable promotions run all checks. Keep separate modules/build, modules/verification and modules/ci, using cbpf_remote_build, cbpf_remote_verification and cbpf_remote_ci. Each owns its ci.yml. Focused work is not full release qualification. Follow docs/architecture/build-ci.md for selection and integration rules. Put build and test code in Python modules under modules/ with pyproject.toml, src and tests. No standalone scripts, scripts directory, shell or PowerShell build scripts. Use python -m to run modules directly from checked-out source; install only declared external Python dependencies for CI, not local wheels. Do not copy the legacy controller.
- Develop with Linux and TCP stubs first. Select real SolidCraft checks to prove geometry; add Windows when the change or integration acceptance needs it. Never claim real desktop evidence from stubs. Use standard Cargo with --locked. Start with the simplest CI that runs the actual executable and tests. Do not add a build framework, custom cache or container merely because it might help.
- Select one application build configuration before compilation. All selected product checks use that executable. Keep routine warm builds short; measure actual rebuild and link times against the current change targets. Measure before optimizing. Keep full release tests separate from routine development feedback when the difference matters.
- Report measured build, test, executable check, setup, artifact upload and total job time separately. Run deliberate warm/source-edit measurements only when the performance task is required or requested. Measure a source-edit rebuild when relevant. Record runner, toolchain, cache state, exact commit and build link. Compare like with like.

## Design history and reports

- Keep numbered changes in [docs/dhf/changes](docs/dhf/changes/README.md). Describe the purpose, scope, implementation and measurable acceptance criteria. Record changes to the agreed design.
- Keep a separate report for every work session in [docs/dhf/reports](docs/dhf/reports/README.md), even if the integration is incomplete. Use the integration ID and a session number. Use the fixed concise report structure in reports/README.md. Put exact commands and long identities in references; link logs rather than reproducing them. Show total compilation separately from job duration. Compare equal scope and use consistent CI labels.
- Record requested duration, observed UTC start/end, measured active time or unknown, and any shortfall or overrun and reason if known. Never defer final session accounting to an unspecified later report. Never invent timing or explain a shortfall without evidence.
- State the goal first in every change. Separate command inputs, expected output, failure behavior, test method and acceptance criteria. Record timings as results, not acceptance criteria unless a limit is specified.
- Finish the integration report after the merge, recording the dev commit and its actual CI result. A report-only commit on dev is allowed for this purpose; it must not change code, tests or build settings. Link earlier session reports instead of rewriting their history.
- If a session ends before a report can be committed, record the same facts in the issue and put them in the DHF at the next integration.

## Writing style

Use plain engineering English in code, comments, commits, issues and documentation. Say what the software does, why a change is needed, how to test it and what was measured. Use short sentences and concrete names. Avoid marketing language, invented abstractions, vague architecture jargon and repeated status prose. Prefer "build", "test", "check", "file" and "function" to elaborate terms. Use technical terms only where they describe an actual mechanism. Do not hide a failed or missing check behind a positive summary.
