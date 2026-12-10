# Build and CI architecture

## Goal

Develop Remote without waiting for unrelated builds. Use one build environment locally and on GitHub Actions. Run the tests needed for the change; keep deliberate performance experiments separate.

Status: I031b aligns configuration ownership with SCPF and the CAD catalog; I005–I008 establish the earlier task runner and platform behavior. See [build instructions](../build.md) for executable commands.

## 1. Files and responsibilities

| File | Responsibility |
| --- | --- |
| docs/plan.md | Ordered integration steps |
| AGENTS.md | Development and integration procedure |
| docs/dhf/changes/ | Goal, design and acceptance criteria per change |
| docs/dhf/reports/ | Actual results, timing, failures and remaining work |
| ci.yml | Permanent branches, roots, pinned dependencies and runner settings |
| build.yml | Exact branch, modules and tasks for current work |
| modules/build/ | Cargo and measured commands; package cbpf_remote_build |
| modules/verification/ | Product, GUI and desktop checks; package cbpf_remote_verification |
| modules/ci/ | Task/platform selection and execution; package cbpf_remote_ci |
| modules/*/ci.yml | Module identity, task ownership, watch and impact |
| modules/*/tests/ | Tests for the owning package |
| .github/workflows/ci.yml | Hosted runners, checkout, setup, invoke module, upload evidence |
| containers/build/ | Dependency-only Docker recipe and qualified digest/input pin |

Use three project-specific Python packages and one Cargo workspace. Verification depends on build; CI depends on both. No standalone scripts, new framework or duplicated build logic.

### Existing repositories

| Repository | ci.yml | build.yml |
| --- | --- | --- |
| SCPF, main | Branches, generated outputs, runtimes and qualification policy | Branch, modules, models and tasks |
| CBPF catalog, main | Branches, dependencies, roots and execution settings | Branch, modules, models, tasks and verification level |
| Remote | Branches, roots, dependency pins and runners | Branch, modules, tasks and platforms |

Reuse the naming and separation. Remote does not need catalog model selection, native worker pools or step-replay machinery. Comparison based on SCPF and catalog root configuration, module discovery and impact selection inspected on 2026-12-10. Remote has Rust application and crate checks rather than model builders.

## 2. Tasks

| Task | Action | Prerequisite |
| --- | --- | --- |
| build | cargo build --locked; produce executable | None |
| test | cargo test --locked; dependency policy and CLI smoke | build |
| transport | cargo test --locked -p cbpf-remote-control; independent graph check | None |
| execution | cargo test --locked -p cbpf-remote-model-execution; independent graph check | None |
| cbpf-source | pinned CBPF source, ModelIR and actual callback integration tests | None |
| gui | Start and close Remote window | build |
| control | Start one SolidCraft desktop; connection, direct box and actual CBPF CLI geometry checks; real editor check when gui also selected | build |
| performance | Warm unchanged, source-edit and restored-source builds; record target state | build |

Run selected tasks in this order. Build the application once if selected. The transport, execution and cbpf-source tasks are independent and can run without the application build. Reuse the target directory; acquire pinned CBPF source and GUI driver preparation once when both relevant checks are selected. Do not edit source for routine builds. A failed prerequisite blocks dependent tasks; record blocked and failed tasks separately. Independent checks may continue. Required failures fail the run.

Tests of all three tooling modules run for build configuration, tooling and product changes. They verify the resolver as well as helpers. Record elapsed time for every command, but only run repeated builds when performance is selected.

## 3. Selection

The change document defines required checks. A matching build.yml requests the tasks for a temporary branch:

```yaml
schema: 1
branch: issue/123-cad-command
modules: all
tasks: [build, test, control]
platforms: [linux]
```

The CI package discovers each `modules/*/ci.yml` as in SCPF and the catalog. Each module implicitly watches its own directory, can declare external paths, and declares self/full impact and owned tasks. The runner defines task order and prerequisites once; duplicate or incomplete ownership is rejected. All three current tooling modules are required when the branch lists them explicitly, or use `modules: all`. Ordinary Cargo commands and dependency checks are implemented by the owning build and verification modules, not in root YAML.

The selection flow is:

```mermaid
flowchart TD
    A[Checkout and event] --> B[Changed paths and exact branch]
    B --> C[Discover module metadata and watch]
    C --> D[Resolve required task and platform scope]
    D --> E[Union matching build.yml request]
    E --> F[Validate prerequisites and select runner]
    F --> G[Build and verification modules]
    G --> H[Evidence and report]
```

Source impact uses the existing Rust responsibilities rather than a list of individual implementation files. Shared tooling or unknown impact uses the full product scope, without the separate performance benchmark. Changes to verification module implementation qualify the complete product because its checks share the executable and report; tooling test-only changes remain isolated. The I031b change records deliberate widening of the former narrow GUI and CAD production rules.

| Change or event | Required tasks |
| --- | --- |
| Documentation only (docs/**, AGENTS.md, README.md) | No product or module tests |
| build.yml only, module tests only, independent image maintenance helpers | Module tests; no product tasks |
| Ordinary application source/tests | build, test |
| Transport crate production | build, test, transport, control |
| Transport crate test-only | transport |
| Standalone execution crate production | build, test, execution, cbpf-source; CAD-facing execution also control |
| Execution test-only | execution; actual CBPF source tests also cbpf-source |
| GUI source | build, test, gui, control; GUI tests retain GUI, editor subtree retains control |
| CAD connection/model-run production and parameter code | build, test, control |
| Shared entrypoint | build, test, gui, control |
| Shared tooling, verification implementation or unknown impact | All seven product tasks, both platforms |
| Prepared image recipe | build, test |
| DEV push | Required checks by changed responsibilities; ignore stale build.yml |
| PR to main / main product push / explicit full run | All eight tasks |

Linux is the ordinary platform. Windows-specific files, embedded engine, crate manifests, source fixture test, source pin, shared tooling, verification implementation and unknown impact retain both-platform checks. A matched temporary selection may add Windows. Module tests and image maintenance keep their existing isolated qualification.

A matching build.yml may add tasks and platforms but cannot remove required checks. A stale selection is ignored and recorded. Unknown tasks, duplicates, unsupported schema or missing prerequisites fail validation. Documentation-only combined with build.yml must still validate selection; an explicit request to run product tasks is honored on temporary branches. On DEV/main do not use a previous issue branch's selection. Do not rely on labels or commit messages to determine scope.

### Platforms and stub tests

Linux is the ordinary development platform. The existing Rust mock TCP servers verify the real protocol, authentication, request sequence, threading and error paths without downloading SolidCraft. Select control explicitly when geometry evidence is required. No stub result constitutes CAD geometry acceptance.

Windows-specific source, tooling/dependency changes, unknown change evidence, stable promotion and manual full runs add Windows. A lightweight Linux planner resolves the exact checkout/event into the runner matrix. A documentation-only event completes on the planner with no further runner. Each selected runner recomputes and compares its scope to the planner output. Local commands use the current host only.

### I046 cross-build experiment

An explicit temporary branch may select `cross-windows`. The build module acquires a checksum-pinned cargo-xwin and cross-builds the actual Windows MSVC application on the existing Linux runner using locked Cargo. It records the PE identity and an unchanged build; it does not change ordinary required tasks or stable acceptance. When the experimental run passes, a Windows-only runtime job downloads the exact candidate artifact from the same run and verifies its checkout, target and bytes before and after the existing CLI, GUI and real SolidCraft checks. This job does not compile. The initial stage-A native Windows baseline remains in its own run. Stage B omits the native Windows build job only for the explicit cross experiment; the single Windows runner recomputes the bound plan and verifies the downloaded application and tests. Normal DEV/main selection remains unchanged. Target-specific dependency graphs are verified on the Linux compiler host. The experimental build also compiles the existing Cargo test harnesses with the same toolchain and records the actual target inventory. Windows executes those test files against the unchanged candidate, including the separately selected CBPF-source tests. Runtime and harness qualification, SDK/CRT pinning, license review and permanent runner policy remain separate acceptance gates. No product dependency or prepared-image SDK is added by the experiment.

## 4. Local and hosted execution

From the repository root:

```sh
python -m pip install ./modules/build ./modules/verification ./modules/ci
python -m cbpf_remote_ci
python -m cbpf_remote_ci --tasks build,test
python -m cbpf_remote_ci --full
```

Explicit local selections allow focused development; they are not merge acceptance evidence. The no-argument local default uses a matching build.yml or build,test,transport. Use --plan to inspect the scope without running product commands. A full local run requires an installed SolidCraft desktop. The hosted module receives trusted event and changed-path information; the planner invokes --ci --plan, and selected runners invoke --ci with the bound plan. Hosted CI validates required scope itself and does not accept a local override as evidence.

The workflow invokes the same resolver and task functions directly from source via PYTHONPATH. Ordinary Linux application build scopes without desktop/source/benchmark tasks use the immutable prepared image when its exact tracked inputs match. Missing or stale pin falls back to native; small standalone checks remain native. The prepared runner binds the digest to the plan, uses the standard Cargo target-directory override and offline Cargo, and exports the actual binary. No SolidCraft or image construction in an ordinary prepared build. I020a separately adds compiled external dependency reuse to ordinary hosted jobs that do not use the prepared image. The pinned Rust Cache action saves dependency artifacts, not product binaries or incremental workspace files. Cargo checks fingerprints; every build and product test records compiler-artifact freshness. A cache restore is not a successful reuse measurement unless Cargo reports the relevant external artifacts fresh. Keep the existing-target edit benchmark distinct from cache transfer and initial dependency preparation. The image omits debugger symbols but retains assertions; native debug and full verification are unchanged. Only pinned external PyYAML is installed. Internal wheel packaging is not required for normal CI. Do not install SolidCraft for build/test-only runs. The artifact uploader must accept evidence-only runs without requiring a product executable. Documentation pushes may run a lightweight plan job, but must not cancel an in-progress product run. Cancel superseded work only within the same temporary PR; preserve independent DEV evidence. Do not make a new build service.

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

A benchmark report includes initial target/cache state, cold or existing-target build, warm build, source-edit and restored-source build, setup, tests, upload and job time where measured. Compare like with like. No invented measurements or performance pass claim without a defined limit. Prioritize incremental build, library reuse and ordinary feedback; cold build is a reference.

## 7. Implementation acceptance for I006

| Case | Expected |
| --- | --- |
| Matching branch requests CAD tests | build,test,control in order; no GUI or repeated build experiment |
| Local build,test selection | Same task functions as CI |
| Stale branch selection | Ignored; correct permanent or local default recorded |
| Invalid selection | Error before product commands |
| GUI-only or CAD-only change | GUI and CAD-facing production source selects the real CAD fixture; ordinary application tests use stubs |
| Shared/unknown or mixed paths | Union or safe full product scope; unknown uses both platforms |
| Documentation-only push while DEV product run is active | No Cargo/desktop; product run not cancelled |
| Build configuration change | Required product tasks, performance only when requested or full |
| Stable promotion | All eight tasks |
| Failed build | Dependent tasks blocked; evidence retained; run fails |
| Failed performance rebuild | Source restored; failure recorded |
| Next PR starts while DEV CI runs | Separate branch and result tracking; neither cancels the other |

I006 and I008 reports record implementation evidence. Platform selection and module ownership are additionally tested in I008. Verify both platforms for the tooling migration, and demonstrate a focused Linux-only run and a documentation-only event.

## 8. Out of scope

Product features, release packaging, new dependency or cache architecture, automatic rollback, catalog or library migration.
