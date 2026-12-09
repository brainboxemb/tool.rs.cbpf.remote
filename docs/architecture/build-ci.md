# Build and CI architecture

## Goal

Develop Remote without waiting for unrelated builds. Use one build environment locally and on GitHub Actions. Run the tests needed for the change; keep deliberate performance experiments separate.

Status: I005/I006 design and implementation, I008 module/platform alignment, I012a application crates and build correction (draft). See [build instructions](../build.md) for executable commands.

## 1. Files and responsibilities

| File | Responsibility |
| --- | --- |
| docs/plan.md | Ordered integration steps |
| AGENTS.md | Development and integration procedure |
| docs/dhf/changes/ | Goal, design and acceptance criteria per change |
| docs/dhf/reports/ | Actual results, timing, failures and remaining work |
| ci.yml | Permanent tasks, execution order, platform settings and selection policy |
| build.yml | Exact branch, modules and tasks for current work |
| modules/build/ | Cargo and measured commands; package cbpf_remote_build |
| modules/verification/ | Product, GUI and desktop checks; package cbpf_remote_verification |
| modules/ci/ | Task/platform selection and execution; package cbpf_remote_ci |
| modules/*/ci.yml | Module identity and task ownership |
| modules/*/tests/ | Tests for the owning package |
| .github/workflows/ci.yml | Hosted runners, checkout, setup, invoke module, upload evidence |

Use three project-specific Python packages and one Cargo workspace. See [application crates](application-crates.md) for enforced Rust package boundaries. Verification depends on build; CI depends on both. No standalone scripts, new framework or duplicated build logic.

### Existing repositories

| Repository | ci.yml | build.yml |
| --- | --- | --- |
| CBPF library, DEV | Active step and verification layers | Branch, steps and layers |
| CBPF catalog, EXP | Branches, dependencies, roots and execution settings | Branch, modules, models, tasks and verification level |
| Remote | Branches, settings, task order and policy | Branch, modules and tasks |

Reuse the naming and separation. Remote does not need catalog model selection, CAD worker pools or step-replay machinery. Comparison based on root configurations inspected on 2026-12-08.

## 2. Tasks

| Task | Action | Prerequisite |
| --- | --- | --- |
| build | cargo build --locked; produce executable | None |
| test | cargo test --locked; dependency policy and CLI smoke | build |
| runtime | Feature-gated consumer, verified guest and fixed CBPF stub callbacks | build |
| gui | Start and close Remote window | build |
| control | Start one SolidCraft desktop; I003 connection and I004 geometry checks | build |
| performance | Warm unchanged, source-edit and restored-source builds; record target state | build |

The root task order runs optional performance checks immediately after build and before executable verification. A failed performance check blocks subsequent checks because source restoration is unproven. The planner selects one configuration: ordinary or Runtime-enabled. Build the selected application and, if selected, the reference example in one Cargo command, then reuse the executable for every selected check. The runtime task only executes the compiled example. Ordinary feature-off builds remain available explicitly. Reuse the target directory. Do not edit source for routine builds. A failed prerequisite blocks dependent tasks; record blocked and failed tasks separately. Independent checks may continue. Required failures fail the run.

Tests of all three tooling modules run for build configuration, tooling and product changes. They verify the resolver as well as helpers. Record elapsed time for every command, but only run repeated builds when performance is selected.

## 3. Selection

The change document defines required checks. A matching build.yml requests the tasks for a temporary branch:

```yaml
schema: 1
branch: issue/123-cad-command
modules: [ci, build, verification]
tasks: [build, test, control]
platforms: [linux]
```

The root ci.yml defines minimum checks using an explicit path-to-task map. Known Rust source uses build/test and package ownership plus reverse dependencies from Cargo metadata, including TCP stub tests. The build configuration is independent of the runtime verification task: GUI-only edits use the editor executable without guest execution. The GUI entrypoint also selects gui. Unknown paths or unavailable change evidence retain the conservative full product scope. Use the union for mixed changes. Missing reliable path evidence means full product checks, not a documentation-only assumption.

| Change or event | Required tasks |
| --- | --- |
| Documentation only (docs/**, AGENTS.md) | No product tasks; record documentation-only plan |
| build.yml only | Resolver tests and selection validation |
| Ordinary product code | build, test |
| GUI code | build, test, gui |
| CAD communication | build, test (TCP stubs) |
| Runtime consumer or adapter | build, test, runtime |
| Shared GUI entry point | build, test, gui |
| Unknown product impact | build, test, runtime, gui, control |
| Build tooling, dependencies or CI policy on temporary PR | build, test, runtime; explicit additional checks for final acceptance |
| DEV build infrastructure integration | All six tasks on both platforms |
| DEV product push | Required checks for changed paths; ignore stale build.yml |
| PR to main / main product push | All six tasks |
| Explicit full run | All six tasks |

A matching build.yml may add tasks and platforms but cannot remove required checks. A stale selection is ignored and recorded. Unknown tasks, duplicates, unsupported schema or missing prerequisites fail validation. Documentation-only combined with build.yml must still validate selection; an explicit request to run product tasks is honored on temporary branches. On DEV/main do not use a previous issue branch's selection. Do not rely on labels or commit messages to determine scope.

### Platforms and stub tests

Linux is the ordinary development platform. The existing Rust mock TCP servers verify the real protocol, authentication, request sequence, threading and error paths without downloading SolidCraft. Select control explicitly when geometry evidence is required. No stub result constitutes CAD geometry acceptance.

Windows-specific source, DEV infrastructure integration, unknown change evidence, stable promotion and manual full runs add Windows. Temporary tooling PRs develop on Linux first. A lightweight Linux planner resolves the exact checkout/event into the runner matrix. A documentation-only event completes on the planner with no further runner. Each selected runner recomputes and compares its scope to the planner output. Local commands use the current host only.

## 4. Local and hosted execution

From the repository root, install the pinned external dependency and configure PYTHONPATH as shown in [build instructions](../build.md). Internal modules execute directly from checked-out source; the hosted planner and runner validate their actual import locations. The pyproject files remain optional package metadata.

```sh
python -m cbpf_remote_ci
python -m cbpf_remote_ci --tasks build,test
python -m cbpf_remote_ci --full
```

Explicit local selections allow focused development; they are not merge acceptance evidence. The no-argument local default uses a matching build.yml or build,test. Use --plan to inspect the scope without running product commands. A full local run requires an installed SolidCraft desktop. The hosted module receives trusted event and changed-path information; the planner invokes --ci --plan, and selected runners invoke --ci with the bound plan. Hosted CI validates required scope itself and does not accept a local override as evidence.

The workflow invokes the same resolver and task functions. Do not install SolidCraft for build/test-only runs. The artifact uploader must accept evidence-only runs without requiring a product executable. Documentation pushes may run a lightweight plan job, but must not cancel an in-progress product run. Cancel superseded work only within the same temporary PR; preserve independent DEV evidence. Do not make a new build service.

## 5. Integration sequence

| Step | Action | Completion |
| --- | --- | --- |
| 1 | Define change and required checks; create issue and branch from DEV | Design recorded |
| 2 | Implement; run focused builds/tests | Relevant checks pass |
| 3 | Open PR; run required checks for the exact proposed merge source | Green required evidence |
| 4 | Squash merge into DEV | Merge SHA recorded |
| 5 | Start next branch from merged DEV | No wait for DEV CI |
| 6 | Review DEV result when available | Record run, SHA and outcome |
| 7 | Write final DHF report and close issue | Evidence complete |

Steps 5 and 6 are independent. If DEV fails, inspect the failure promptly; do not merge dependent changes or promote main until repaired. Independent design or implementation may continue. A failed or cancelled run is not proof of success. Re-run the affected scope against the relevant source if evidence is missing. Do not silently substitute evidence from a different source tree.

Reports never trigger product qualification by themselves. A report-only commit cannot invalidate successful evidence for unchanged product source. A report may remain pending while DEV runs. Do not rewrite earlier session reports.

## 6. Evidence

Record checkout SHA, base/event, selected tasks, selection reason, platform, toolchain, dependency versions, task result and elapsed time. Record skipped and blocked checks explicitly. Use existing build-evidence directory and upload available logs on failure. Include the executable only if built. Retain the independent CAD measurement for control runs.

A benchmark report includes initial target/cache state, cold or existing-target build, warm build, source-edit and restored-source build, setup, tests, upload and job time where measured. Compare like with like. No invented measurements or performance pass claim without a defined limit. See I012a for explicit warm build and GUI-edit targets.

## 7. Implementation acceptance for I006

| Case | Expected |
| --- | --- |
| Matching branch requests CAD tests | build,test,control in order; no GUI or repeated build experiment |
| Local build,test selection | Same task functions as CI |
| Stale branch selection | Ignored; correct permanent or local default recorded |
| Invalid selection | Error before product commands |
| GUI-only or CAD-only change | GUI smoke or stub tests respectively, real CAD only when explicitly selected |
| Shared/unknown or mixed paths | Union or safe full product scope; unknown uses both platforms |
| Documentation-only push while DEV product run is active | No Cargo/desktop; product run not cancelled |
| Build configuration change | Focused development; full DEV integration and explicit final acceptance |
| Stable promotion | All six tasks |
| Failed build | Dependent tasks blocked; evidence retained; run fails |
| Failed performance rebuild | Source restored; failure recorded |
| Next PR starts while DEV CI runs | Separate branch and result tracking; neither cancels the other |

I006 and I008 reports record implementation evidence. Platform selection and module ownership are additionally tested in I008. Verify both platforms for the tooling migration, and demonstrate a focused Linux-only run and a documentation-only event.

## 8. Out of scope

Product features, release promotion, custom build/cache infrastructure, automatic rollback, catalog or library migration.

## Cargo cache

The hosted build uses Swatinem/rust-cache for selected product builds, keyed by configuration, target directory, root Cargo.toml hash and the action's standard compiler/OS/dependency key. Failed jobs do not save. Retain the action's default dependency-only cache: all five workspace packages rebuilt after fresh checkout even when workspace caching was enabled. Avoid persisting those ineffective outputs; existing cache hits may still include the old workspace files until a new key is populated. Report exact cache hit and actual rebuilt packages, not just target presence. In run 48282088991, the cache restored 205 external units; all five local packages still rebuilt on the fresh checkout. Same-target UI edits reuse the independent libraries. Cross-PR cache sharing is not established by two runs on the same PR; DEV populates the base-branch cache after integration. No cache is restored for documentation-only planning.
