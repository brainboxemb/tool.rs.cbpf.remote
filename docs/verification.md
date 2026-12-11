# CBPF Remote — Verification Specification

Status: proposed recovery baseline, 2026-12-11. Review before changing product code or CI scope. Applies to issues #195 (working application), #192 (build and qualification), and the approved I043 isolation target. Evidence baseline: DEV 5aba74bb6827b9d4b0d0dc8607043bedb69f6c2d. This is a specification, not a test result.

## 1. Goal

Deliver one working Remote executable. Build and verify each functional block independently where possible. Test the actual product through its shared application commands and local MCP interface; use the GUI for interaction and rendering checks. Do not repeatedly qualify CBPF or SolidCraft geometry algorithms in Remote.

One Cargo workspace, one lockfile, one delivered executable, one shared Run/Apply implementation. Keep the existing transport, document ownership and I043 sandbox boundary. No new test framework, build framework, runtime, service or protocol. A functional block is a responsibility, not necessarily a new crate.

## 2. Functional blocks

| Block | Current implementation | Independent build/check today | Intended dependency boundary |
| --- | --- | --- | --- |
| B01 Control transport | crates/control | cargo test --locked -p cbpf-remote-control | Protocol and TCP only; no GUI, Python or SolidCraft installation |
| B02 Document and workspace | src/document, src/project, src/explorer, editor state | Application Rust tests filtered to relevant modules | Source revisions, tabs, files, project snapshots; no CAD or interpreter |
| B03 Model execution | crates/model-execution | cargo test --locked -p cbpf-remote-model-execution; selected feature-specific tests | Execution and isolation; no GUI or production socket ownership |
| B04 WASM guest | crates/model-guest | cargo build --locked -p cbpf-remote-model-guest --target wasm32-unknown-unknown --profile guest (existing pinned flags through build module) | RustPython and CBPF; one production guest identity after I045b |
| B05 Application CAD operations | src/connection, src/model_run, src/parameters | Application Rust tests filtered to owner/parameter modules | Shared connection, Run, Apply, publication and document scope; depends on B01–B04 |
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
| T10 | B01/B05/B06 | Start actual Remote and installed/pinned SolidCraft; connect via normal discovery, check, disconnect/reconnect | Authenticated connection to correct desktop; independent original geometry/revision unchanged | Actual app local MCP; existing product CLI/GUI smoke until MCP is qualified |
| T11 | B02–B06 | Run parameter_box, edit width/wall, Apply twice, Run again | Five expected user parameters; 3 distinct independently measured Run/Apply documents (56980, 70520, 68000 mm³ for existing edited fixture); next Run succeeds; both source tabs and saved bytes unchanged | Actual app; independent SolidCraft control; existing I031 fixture values |
| T12 | B02–B06 | Exact catalog Bolted Flange standalone source and project with approved import | One closed body, nominal volume 87289.15187999241 mm³ ±0.01, bounds [-50,-50,0]–[50,50,26] ±0.0001 mm; eight user parameters/units; stable revision; project import snapshot correct | Actual app, independent SolidCraft measurement; standalone fixture pinned in I070 #200; imported project test remains to be implemented |
| T13 | B05/B06 | Read Communication after Run and Apply | Actual dotted CAD names, request ID, named action ID, outcome, duration; selected bounded redacted request/response; no token | Actual app MCP and GUI; full payload inspection not implemented |
| T14 | B08 | Connect deterministic ACP peer; select source/context; refuse stale edit; revoke | Correct context and approval, no unintended file/CAD operation; scoped agent isolation preserved | Local peer; real product acceptance for granted model workflow after I043 qualification |
| T15 | Product | Relocate exact built binary; launch, run model and inspect result | One delivered executable, no system Python/CBPF checkout/runtime directory; same hash as qualified binary | Actual binary on Linux and Windows; separate manual visual acceptance |

T11 must also compare all expected parameter values from the fixture, not merely count rows. T12 must compare the catalog expected parameter values: flange diameter 100 mm, thickness 10 mm, hub diameter 44 mm, hub height 16 mm, bore diameter 24 mm, bolt diameter 9 mm, bolt circle 70 mm, bolt count 6 (unitless). The catalog remains responsible for complete hole and face verification. For project imports, verify a small project with a helper first; do not pretend the standalone catalog source tests imports.

For T04 retain negative tests for isolation, memory/fuel/traffic bounds, authorization, cancellation, stale document and sticky failure. They are mandatory, not optional speed optimizations. Replace large repeated interpreter evaluations with small deterministic test inputs when the property is independent of Python/CBPF. Keep one representative actual guest check to catch integration errors. Do not reuse guest mutable state between untrusted runs. Reuse an immutable compiled guest module when safe and identity-matched; fresh Store/instance and session state per evaluation.

## 4. Qualification levels and build scope

| Level | Scope | When |
| --- | --- | --- |
| L1 Block | Relevant unit/component tests; independently build affected existing crate, or filtered app test binary | Every change; fastest feedback |
| L2 Integration | Actual dependent blocks, exact executable build once, relevant product command flow; focused GUI or actual SolidCraft only when behavior requires it | PR and DEV changed responsibility |
| L3 Product | T01–T15 as applicable; exact single executable and actual workflow on Linux and Windows; all isolation requirements, manual visual/installation acceptance and report | Release/promotion or changed shared execution/dependencies |

Target behavior: ordinary editor change -> document/editor checks, app build, focused interaction; not standalone guest experiments. Transport change -> transport tests and relevant product connection/CAD checks; not unrelated Assistant tests. Guest or execution change -> guest/host isolation and actual Run/Apply, no unrelated UI requalification unless its boundary changes. Project/parameter change -> focused source/parameter and actual product CAD flow. MCP change -> HTTP/command equivalence and affected product actions. Unknown/shared interface change -> conservative dependent scope. Windows-specific change requires Windows; final product acceptance requires both. Changes to tooling qualify the actual affected task and resolver; no blanket product rerun solely because a report or fixture file changed, once the new resolver's selection tests prove coverage. Documentation-only changes have no product build.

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

Record per case wall time, compilation, cache restore, guest module compile/instantiate, fixture setup, actual evaluation, SolidCraft startup and independent inspection. Record cache key/hit and Cargo freshness. A cold external-dependency build is a dependency preparation event, not an ordinary development baseline. Reuse qualified compiled dependencies across normal branches; investigate cache scope, eviction and runner/toolchain/feature identity before changing cache keys. Prove with two different PRs based on DEV and an unchanged dependency lock: exact key available, Cargo external dependencies fresh, no full recompilation. A cache restore alone does not establish freshness. No routine cold builds after warm preparation except justified invalidation or documented cache loss; never reuse incompatible artifacts. Reuse existing CI tools and caches; no new cache service.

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

Keep the actual product workflow as the acceptance route. Once I045b #187 and I069 #199 are qualified, migrate equivalent historical probe and live CAD coverage to the single production guest and actual executable command tests. For every old case, record its property, replacement test ID and passing evidence before retiring it; preserve any unique sandbox/admission evidence. Until that is proven, do not delete the old tests or relax guards. Do not rebuild a second experimental guest for an ordinary app-only change after equivalent production coverage exists.

I066/I067/I070 Windows app cold builds 547.297/458.594/460.437 s versus I067 repeat 31.468 s with the same cache key; source-only changes should not routinely recompile external dependencies. Logs show explicit No cache found; cause not verified because cache inventory access was denied by the connector. I070 Linux exact catalog Run passed (1.714 s CLI, 27 CAD calls, no parameter error); Windows job cancelled at 20 minutes. I069 HTTP initialization and command count tests failed. I045b Windows GUI Apply failed. These are open product blockers, not green acceptance.

## 7. Test report and acceptance

For each case: ID, block, exact executable/guest hash where relevant, source revision and dependency pins, preconditions, expected result, actual result, platform, elapsed time, PASS/FAIL/BLOCKED/NOT RUN and evidence path. A skipped or cancelled required case cannot pass. Record failed test evidence even if later cases are blocked. Existing report.py and evidence directory remain the reporting mechanism; adapt rather than add another framework.

Recovery order: approve this specification; establish reliable warm build and independent block selection; finish shared production execution and local MCP; run the basic product workflow and fix failures; replace proven duplicate experimental checks; qualify both platforms and the exact binary. No new feature expansion until the ordinary workflow is accepted.

## References

- docs/architecture/product.md, docs/architecture/build-ci.md, docs/build.md, AGENTS.md
- docs/dhf/changes/0043-sandbox-document-interface.md
- docs/dhf/reports/I066-01.md
- modules/ci/src/cbpf_remote_ci/config.py
- modules/verification/src/cbpf_remote_verification/wasm.py
- crates/model-execution/tests/wasm_execution_probe.rs
- GitHub Actions 48821824683, 48822749695, 48826326498, 48826227343, 48826784342; exact tested source and results in their logs.
