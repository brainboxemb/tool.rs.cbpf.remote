# Build and CI architecture

## Goal

Develop Remote without waiting for unrelated builds. Use one build environment locally and on GitHub Actions. Run the tests needed for the change; keep deliberate performance experiments separate.

Status: proposed I005 design. [Current build instructions](../build.md) remain valid until I006 implements this document.

## 1. Files and responsibilities

| File | Responsibility |
| --- | --- |
| docs/plan.md | Ordered integration steps |
| AGENTS.md | Development and integration procedure |
| docs/dhf/changes/ | Goal, design and acceptance criteria per change |
| docs/dhf/reports/ | Actual results, timing, failures and remaining work |
| ci.yml | Permanent tasks, execution order, platform settings and selection policy |
| build.yml | Exact branch, modules and tasks for current work |
| modules/ci/ci.yml | Module identity and owned paths |
| modules/ci/src/buildctl/ | Resolve the plan and execute it locally or in CI |
| modules/ci/tests/ | Verify the build module |
| .github/workflows/ci.yml | Hosted runners, checkout, setup, invoke module, upload evidence |

Use the existing Python module and Cargo workspace. No standalone scripts, new framework or duplicated build logic.

### Existing repositories

| Repository | ci.yml | build.yml |
| --- | --- | --- |
| CBPF library, DEV | Active step and verification layers | Branch, steps and layers |
| CBPF catalog, EXP | Branches, dependencies, roots and execution settings | Branch, modules, models, tasks and verification level |
| Remote | Branches, settings, task order and policy | Branch, modules and tasks |

Reuse the naming and separation. Remote does not need catalog model selection, native worker pools or step-replay machinery. Comparison based on root configurations inspected on 2026-12-08.

## 2. Tasks

| Task | Action | Prerequisite |
| --- | --- | --- |
| build | cargo build --locked; produce executable | None |
| test | cargo test --locked; dependency policy and CLI smoke | build |
| gui | Start and close Remote window | build |
| control | Start one SolidCraft desktop; I003 connection and I004 geometry checks | build |
| performance | Warm unchanged, source-edit and restored-source builds; record target state | build |

Run selected tasks in this order. Build once. Reuse the target directory. Do not edit source for routine builds. A failed prerequisite blocks dependent tasks; record blocked and failed tasks separately. Independent checks may continue. Required failures fail the run.

CI module tests run for build configuration, tooling and product changes. They verify the resolver as well as helpers. Record elapsed time for every command, but only run repeated builds when performance is selected.

## 3. Selection

The change document defines required checks. A matching build.yml requests the tasks for a temporary branch:

```yaml
schema: 1
branch: issue/123-cad-command
modules: [ci]
tasks: [build, test, control]
```

The root ci.yml defines minimum checks using an explicit path-to-task map. Shared and unclassified product paths require both desktop checks. Use the union for mixed changes. Missing reliable path evidence means full product checks, not a documentation-only assumption.

| Change or event | Required tasks |
| --- | --- |
| Documentation only (docs/**, AGENTS.md) | No product tasks; record documentation-only plan |
| build.yml only | Resolver tests and selection validation |
| Ordinary product code | build, test |
| GUI code | build, test, gui |
| CAD communication | build, test, control |
| Shared entry point, unknown product impact | build, test, gui, control |
| Build tooling, dependencies or CI policy | build, test, gui, control, performance |
| DEV product push | Required checks for changed paths; ignore stale build.yml |
| PR to main / main product push | All five tasks |
| Explicit full run | All five tasks |

A matching build.yml may add tasks but cannot remove required checks. A stale selection is ignored and recorded. Unknown tasks, duplicates, unsupported schema or missing prerequisites fail validation. Documentation-only combined with build.yml must still validate selection; an explicit request to run product tasks is honored on temporary branches. On DEV/main do not use a previous issue branch's selection. Do not rely on labels or commit messages to determine scope.

## 4. Local and hosted execution

From the repository root:

```sh
python -m pip install ./modules/ci
python -m buildctl
python -m buildctl --tasks build,test
python -m buildctl --full
```

These last two options are proposed I006 interfaces. Explicit local selections allow focused development; they are not merge acceptance evidence. The no-argument local default uses a matching build.yml or build,test. A full local run requires an installed SolidCraft desktop. The hosted module receives trusted event and changed-path information; --ci prepares hosted-only graphics and desktop prerequisites. Hosted CI validates required scope itself and does not accept a local override as evidence.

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

A benchmark report includes initial target/cache state, cold or existing-target build, warm build, source-edit and restored-source build, setup, tests, upload and job time where measured. Compare like with like. No invented measurements or performance pass claim without a defined limit. Aim for a warm development build within five minutes.

## 7. Implementation acceptance for I006

| Case | Expected |
| --- | --- |
| Matching branch requests CAD tests | build,test,control in order; no GUI or repeated build experiment |
| Local build,test selection | Same task functions as CI |
| Stale branch selection | Ignored; correct permanent or local default recorded |
| Invalid selection | Error before product commands |
| GUI-only or CAD-only change | Correct related desktop task |
| Shared/unknown or mixed paths | Union or safe full product scope |
| Documentation-only push while DEV product run is active | No Cargo/desktop; product run not cancelled |
| Build configuration change | All required tasks and performance |
| Stable promotion | All five tasks |
| Failed build | Dependent tasks blocked; evidence retained; run fails |
| Failed performance rebuild | Source restored; failure recorded |
| Next PR starts while DEV CI runs | Separate branch and result tracking; neither cancels the other |

Add resolver and execution tests for these cases. Verify hosted Linux and Windows on an actual implementation PR. Record before/after timing and required task results. No claim that this design has already changed CI.

## 8. Out of scope

Product features, release packaging, new dependency or cache architecture, automatic rollback, catalog or library migration.
