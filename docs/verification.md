# CBPF Remote — Verification Specification

Status: recovery specification, 2026-12-11. The maintainer directed two independent development tracks at 17:41 UTC. The implementation and CI selection still require verification. Applies to issues #195 (working application), #192 (build and testing), and the approved I043 isolation target. Evidence baseline: DEV 5aba74bb6827b9d4b0d0dc8607043bedb69f6c2d. This is a specification, not a test result.

## 1. Goal

Deliver one working Remote executable. Build and verify each functional block independently where possible. Test the actual product through its shared application commands and local MCP interface; use the GUI for interaction and rendering checks. Do not repeatedly test CBPF or SolidCraft geometry algorithms in Remote.

One Cargo workspace, one lockfile, one executable per release variant, one shared application-level Run/Apply workflow. Keep the existing transport, document ownership and I043 sandbox boundary. No new test framework, build framework, runtime, service or protocol. A functional block is a responsibility, not necessarily a new crate.

### Two independent development tracks (maintainer decision, 2026-12-11)

| Track | Deliverable | Required tests |
| --- | --- | --- |
| A — ordinary Remote | Working trusted-local CAD workbench using the existing embedded RustPython execution; no Wasmtime or WASM guest requirement | Connect, editor, project imports, Run, parameters, Apply, Communication, local MCP testing, exact executable on Linux and Windows |
| B — isolated execution | Independently buildable and testable WASM execution block, then an isolated Remote variant using the same workbench | I043 V01–V09 as applicable, guest/host resource limits, CAD scope, provenance, cancellation, external agent containment, then the common product workflow |

Both variants may be released independently (maintainer clarification, 2026-12-11 17:43 UTC). Each must have a separate build invocation/job, selected execution dependencies, test result, executable artifact and release decision. Neither variant is a mandatory second build step in the other's pipeline. Use distinct artifact names, version/variant identity and release records to prevent mixing evidence; exact naming remains an implementation choice. The ordinary variant must never link Wasmtime or build a guest. The isolated variant must not fall back to trusted-local evaluation. Track A can release while Track B is unfinished. Track B can develop and test its engine without compiling the GUI or blocking Track A releases. Both share the application command and CAD transport interfaces; no fork of the editor, project management, parameter state or CAD semantics. Proposed implementation: existing native evaluator for A and existing WASM crate/feature boundary for B, with explicitly selected build variants, not a third interpreter or two divergent products. The eventual common isolated execution goal remains open; migration is a later separately accepted integration, not a prerequisite for the ordinary release.

Track A is not a security sandbox. Retain restrictive provenance and admission; no agent-originated or unknown-provenance source in its trusted execution path. Its local MCP test interface may automate explicitly authorized trusted local fixtures/workspace actions, not inject arbitrary agent code or grant general host/CAD access. Assistant autonomous authoring/execution and uncontained agent launch remain unavailable until Track B meets the applicable isolation and containment requirements. Build variant selection cannot bypass these checks.

The ordinary release must be demonstrably free of Wasmtime and WASM guest build/runtime requirements. Prove with Cargo dependency graph, build log and relocated executable, not just a runtime switch. Track B retains its own guest and host tests. Shared source/interface changes select the affected checks in both tracks; a B-only failure does not invalidate an A executable that passed its tests unless a shared requirement is affected.

## 2. Functional blocks

| Block | Current implementation | Independent build/check today | Intended dependency boundary |
| --- | --- | --- | --- |
| B01 Control transport | crates/control | cargo test --locked -p cbpf-remote-control | Protocol and TCP only; no GUI, Python or SolidCraft installation |
| B02 Document and workspace | src/document, src/project, src/explorer, editor state | Application Rust tests filtered to relevant modules | Source revisions, tabs, files, project snapshots; no CAD or interpreter |
| B03 Model execution | crates/model-execution | cargo test --locked -p cbpf-remote-model-execution; selected feature-specific tests | Separate trusted-local and isolated build configurations; no GUI or production socket ownership |
| B04 WASM guest | crates/model-guest | cargo build --locked -p cbpf-remote-model-guest --target wasm32-unknown-unknown --profile guest (existing pinned flags through build module) | Track B only: RustPython and CBPF; one production guest identity after I045b |
| B05 Application CAD operations | src/connection, src/model_run, src/parameters | Application Rust tests filtered to owner/parameter modules | Shared connection, Run, Apply, publication and document scope; depends on B01/B02 and selected B03 execution; B04 only in Track B |
| B06 Local MCP and commands | src/gui/commands.rs (I066), proposed I069 listener/bridge | Application command and HTTP tests; I069 not integrated | Thin authenticated adapter to B02/B05; never a second CAD execution path |
| B07 Workbench | src/gui, src/reference | Application Rust tests plus targeted GUI smoke | Presentation and user input; same application commands as B06 |
| B08 Assistant | src/assistant, src/gui/assistant | Application Rust tests with deterministic peer | Optional agent adapter; depends on scoped document/command interface; no direct CAD or ambient tools |

B01, B03 and B04 are existing independently buildable crates. B02, B05–B08 are not independently linkable packages today; a filtered test still builds the app test binary. Do not claim otherwise. First separate their existing modules from GUI and heavyweight dependencies where the dependency graph proves this is needed. A simple test filter is sufficient when it gives fast feedback; create a library boundary only when independently compiling a substantial block removes a measured dependency or build cost. Do not create a crate per screen or per test. Keep source ownership in one place. Cargo must rebuild dependent blocks when their actual interface or features change.

## 3. Test cases

Test inputs and expected results are specified before implementation. Tests use temporary source and disposable CAD documents; no user files or production credentials. Stub tests verify Remote logic, not real geometry. The actual executable and an independent SolidCraft observation establish product acceptance.

| ID | Block | Input / action | Required observation | Method |
| --- | --- | --- | --- | --- |
| T01 | B01 | Valid and wrong token; success, refusal, malformed reply, lost reply | Correct correlation; bounded failure; no retry of uncertain write; no credential in trace | Local TCP stub, real transport |
| T02 | B02 | Open two source tabs, edit one without saving, switch, close with cancel | Exact active source/revision, dirty tab and untouched disk; stale snapshot rejected | Rust tests, temporary directory |
| T03 | B02 | Open proj.yml and approved helper import; missing/escaping import | Correct immutable source snapshot; missing or outside path refused without executing | Rust tests; product integration T12 |
| T04 | B03/B04 | Small valid source, invalid source, forbidden host capability, timeout/cancel | Valid result; no CAD on invalid/load-time callback; forbidden operation remains denied even if Python catches error; bounded stop and recovery | Small guest/host unit tests; real production guest for one representative isolation check |
| T05 | B05 | Connect, Check, Disconnect; missing discovery file, invalid port | State/action ID, actionable failure, correct selected endpoint; no unintended CAD change | Stub and temporary discovery data; real desktop T10 |
| T06 | B05 | Run captured source; change active document or source revision before Apply | Correct result binding; stale action refused; prior CAD unchanged; partial failed run not published | Stub/owner tests; real desktop T11 |
| T07 | B05 | Edit two parameters, revert, Apply twice | Pending values separate; confirmed values from correct revision; previous document and source preserved | Owner tests; real desktop T11 |
| T08 | B06 | MCP initialize/list/call, missing token, invalid args, revoked session | Exact tool schema, refusal without dispatch, same action ID and state as GUI; no extra authority | Real local HTTP against app owner; executable T10–T13 |
| T09 | B07 | Open window, editor action, tab selection, Communication selection | Correct state rendered; usable controls, same dispatch; actual command/action names; selected request/reply or explicit unavailable result | Focused GUI smoke and manual visual checks |
| T10 | B01/B05/B06 | Start actual Remote and installed/pinned SolidCraft; connect via normal discovery, check, disconnect/reconnect | Authenticated connection to correct desktop; independent original geometry/revision unchanged | Actual app local MCP; existing product CLI/GUI smoke until MCP passes its tests |
| T11 | B02–B06 | Run parameter_box, edit width/wall, Apply twice, Run again | Five expected user parameters; 3 distinct independently measured Run/Apply documents (56980, 70520, 68000 mm³ for existing edited fixture); next Run succeeds; both source tabs and saved bytes unchanged | Actual app; independent SolidCraft control; existing I031 fixture values |
| T12 | B02–B06 | Exact catalog Bolted Flange standalone source and project with approved import | One closed body, nominal volume 87289.15187999241 mm³ ±0.01, bounds [-50,-50,0]–[50,50,26] ±0.0001 mm; eight user parameters/units; stable revision; project import snapshot correct | Actual app, independent SolidCraft measurement; standalone fixture pinned in I070 #200; imported project test remains to be implemented |
| T13 | B05/B06 | Read Communication after Run and Apply | Actual dotted CAD names, request ID, named action ID, outcome, duration; selected bounded redacted request/response; no token | Actual app MCP and GUI; full payload inspection not implemented |
| T14 | B08 | Connect deterministic ACP peer; select source/context; refuse stale edit; revoke | Correct context and approval, no unintended file/CAD operation; scoped agent isolation preserved | Local peer; real product acceptance for granted model workflow after the I043 tests pass |
| T15 | Product | Relocate exact built binary; launch, run model and inspect result | One delivered executable, no system Python/CBPF checkout/runtime directory; same hash as tested binary | Actual binary on Linux and Windows; separate manual visual acceptance |

### Desktop model integration regressions

The following additional Standard control cases exercise the actual executable and independently observe SolidCraft results. They are integration checks for the model transport and document lifecycle, not a second general geometry test suite.

| Report case | Input and action | Required observation |
| --- | --- | --- |
| CAD-014 (I110) | Unchanged catalog Bracket; save/reopen, change width 60 → 70 mm and hole diameter 8 → 10 mm | Single closed body, independent volume and bounds, both through bores with void/material points, source and previous documents preserved. |
| CAD-015 (I112) | 20 × 12 × 6 mm box; draft opposing planar faces by +5°, then edit to −5°, saving and reopening each | Independent analytic volume, bounds, 12 inside/outside points at three stations, confirmed angle, source and previous documents preserved. |
| CAD-016 (I112/S156) | Direct negative 12 mm extrusion of the named trapezoid on YZ offset 24 mm; draft the two original inclined flanks, +5° then −5° | Independent analytic volume, bounds, 36 inside/outside points at three stations and three heights, confirmed angle, both saved reopens, source and previous documents preserved. |
| CAD-017 (I115/S157) | Drafted-box join on stock with immediate linear row, count 3 → 2 | One closed receiver, independent volume and bounds, retained and removed row member point classifications, confirmed count and saved reopen. |
| CAD-018 (I115/S157) | Drafted-box cut on stock, its own immediate linear row and YZ mirror of both, count 3 → 2 | One closed receiver, independent volume and bounds, retained and removed positions in both mirrored rows, confirmed count and saved reopen. |

All five cases require an actual Standard executable and pinned Desktop on Linux and Windows. Missing or incorrect evidence must not pass. The Desktop ray diagnostic remains informational; it is not the geometry oracle. No claim is made for named Draft after other body operations or applied Draft repetition outside the specific S157 join and cut-row cases.

T11 must also compare all expected parameter values from the fixture, not merely count rows. T12 must compare the catalog expected parameter values: flange diameter 100 mm, thickness 10 mm, hub diameter 44 mm, hub height 16 mm, bore diameter 24 mm, bolt diameter 9 mm, bolt circle 70 mm, bolt count 6 (unitless). The catalog remains responsible for complete hole and face verification. For project imports, verify a small project with a helper first; do not pretend the standalone catalog source tests imports.

Track A requires T01–T03, T05–T13 and T15, plus trusted-local execution, refusal of untrusted source, bounded failure and recovery. T14 and the isolation portions of T04 are Track B requirements; the ordinary product must explicitly report them as outside its supported scope, never as passed. Track B first tests T04 and I043 V01–V09 independently, then the common product cases for its own binary.

For T04 retain negative tests for isolation, memory/fuel/traffic bounds, authorization, cancellation, stale document and sticky failure. They are mandatory, not optional speed optimizations. Replace large repeated interpreter evaluations with small deterministic test inputs when the property is independent of Python/CBPF. Keep one representative actual guest check to catch integration errors. Do not reuse guest mutable state between untrusted runs. Reuse an immutable compiled guest module when safe and identity-matched; fresh Store/instance and session state per evaluation.

## 4. Test levels and build scope

| Level | Scope | When |
| --- | --- | --- |
| L1 Block | Relevant unit/component tests; independently build affected existing crate, or filtered app test binary | Every change; fastest feedback |
| L2 Integration | Actual dependent blocks, exact executable build once, relevant product command flow; focused GUI or actual SolidCraft only when behavior requires it | PR and DEV changed responsibility |
| L3 Product | Track-specific required cases; exact single executable and actual workflow on Linux and Windows; Track B includes all applicable isolation requirements; manual visual/installation acceptance and report | Release/promotion or changed shared execution/dependencies |

Target behavior: ordinary editor change -> document/editor checks, app build, focused interaction; not standalone guest experiments. Transport change -> transport tests and relevant product connection/CAD checks; not unrelated Assistant tests. Guest or execution change -> guest/host isolation and actual Run/Apply, no unrelated UI retesting unless its boundary changes. Project/parameter change -> focused source/parameter and actual product CAD flow. MCP change -> HTTP/command equivalence and affected product actions. Unknown/shared interface change -> conservative dependent scope. Windows-specific change requires Windows; final product acceptance requires both. Changes to tooling test the actual affected task and resolver; no blanket product rerun solely because a report or fixture file changed, once the new resolver's selection tests prove coverage. Documentation-only changes have no product build.

Track A build/test and release selection must not invoke B-only guest builds, Wasmtime probes or live WASM CAD fixtures. Independently test and publish each variant from its own build result; never require a combined build or combined green release gate. Shared changes may trigger two separate builds, with independent results. Track B build/test does not require the workbench except for its product integration gate. Verify selection with a regression proving that an intentionally failing B-only test cannot block A and that a shared interface regression selects both affected tracks. Use the existing module runner, Cargo package/feature selections and task ownership; do not introduce a parallel CI framework.

Existing CI tasks and paths are in docs/architecture/build-ci.md. The present resolver widens changes under modules/verification implementation to all owned tasks and both platforms, and cbpf-source invokes multiple historical WASM builds and probes. The above is the proposed replacement policy; until revised and verified, existing required checks remain binding. Do not bypass them with a branch selection.

## 5. Runtime targets

Proposed engineering targets to review, not measured pass claims or automatic timeouts:

| Measurement | Target |
| --- | ---: |
| Ordinary deterministic unit test | <100 ms |
| Typical focused block test group, excluding compile | <5 s |
| Focused command/owner integration, excluding application start | <10 s |
| One small real production guest Run after host preparation | <3 s |
| Routine cached PR feedback, including setup/build/selected tests | ≤120 s goal |
| Full product and release checks | Measure separately; never hide a failure by increasing a timeout |

Record per case wall time, compilation, cache restore, guest module compile/instantiate, fixture setup, actual evaluation, SolidCraft startup and independent inspection. Record cache key/hit and Cargo freshness. A cold external-dependency build is a dependency preparation event, not an ordinary development baseline. Reuse verified compiled dependencies across normal branches; investigate cache scope, eviction and runner/toolchain/feature identity before changing cache keys. Prove with two different PRs based on DEV and an unchanged dependency lock: exact key available, Cargo external dependencies fresh, no full recompilation. A cache restore alone does not establish freshness. No routine cold builds after warm preparation except justified invalidation or documented cache loss; never reuse incompatible artifacts. Reuse existing CI tools and caches; no new cache service.

## 6. Existing evidence and simplification

I070 Linux run 48826784342, job 150130278493: measured command wall times include Cargo compilation/launch and tests; they are not individual test-body times.

| Existing command | Wall time |
| --- | ---: |
| Actual CBPF WASM guest build | 8.858 s |
| Wasmtime CBPF validation tests | 54.732 s |
| Actual CBPF WASM execution probe build | 12.792 s |
| Wasmtime CBPF command probe | 79.932 s |
| WASM live CAD fixture build | 7.560 s |
| WASM live CAD fixture | 66.077 s |
| Total | 229.951 s |

The 79.932 s command runs actual_cbpf_backend_command in crates/model-execution/tests/wasm_execution_probe.rs: eight probe evaluations (success, invalid, early callback, unexpected command, oversized reply, refusal, repeated call, recovery) plus two representative models. It also constructs separate ExecutionProbe and Execution instances from a 52,617,030-byte guest. Recorded individual successful evaluation times: first 0.781 s, recovery 0.742 s, independent_bodies 0.922 s, parameter_box 0.851 s. These values do not explain all wall time. Measure host compilation, Cargo build, instantiation and each case before changing code. Do not conclude that one model evaluation took 80 s.

Keep the actual product workflow as the acceptance route. Restore I069 #199 for Track A trusted-local tests independently of I045b #187. On Track B, once I045b passes its tests, migrate equivalent historical probe and live CAD coverage to the single production guest and actual isolated executable command tests. For every old case, record its property, replacement test ID and passing evidence before retiring it; preserve any unique sandbox/admission evidence. Until that is proven, do not delete the old tests or relax guards. Do not rebuild a second experimental guest for an ordinary app-only change after equivalent production coverage exists.

I066/I067/I070 Windows app cold builds 547.297/458.594/460.437 s versus I067 repeat 31.468 s with the same cache key; source-only changes should not routinely recompile external dependencies. Logs show explicit No cache found; cause not verified because cache inventory access was denied by the connector. I070 Linux exact catalog Run passed (1.714 s CLI, 27 CAD calls, no parameter error); Windows job cancelled at 20 minutes. I069 HTTP initialization and command count tests failed. I045b Windows GUI Apply failed. These are open product blockers, not green acceptance.

## 7. Test report and acceptance

For each case: ID, block, exact executable/guest hash where relevant, source revision and dependency pins, preconditions, expected result, actual result, platform, elapsed time, PASS/FAIL/BLOCKED/NOT RUN and evidence path. A skipped or cancelled required case cannot pass. Record failed test evidence even if later cases are blocked. Existing report.py and evidence directory remain the reporting mechanism; adapt rather than add another framework.

Recovery order: implement independent track selection and reliable warm builds; finish Track A local MCP, Connect, Run, Apply, project imports and Communication; test and release the ordinary executable on both platforms. In parallel, test Track B independently, simplify duplicate probes and complete I045b and containment before integrating the isolated variant. Do not make Track A release depend on unfinished Track B. No unrelated feature expansion until the ordinary workflow is accepted.

## References

- docs/architecture/product.md, docs/architecture/build-ci.md, docs/build.md, AGENTS.md
- docs/dhf/changes/0043-sandbox-document-interface.md
- docs/dhf/reports/I066-01.md
- modules/ci/src/cbpf_remote_ci/config.py
- modules/verification/src/cbpf_remote_verification/wasm.py
- crates/model-execution/tests/wasm_execution_probe.rs
- GitHub Actions 48821824683, 48822749695, 48826326498, 48826227343, 48826784342; exact tested source and results in their logs.
