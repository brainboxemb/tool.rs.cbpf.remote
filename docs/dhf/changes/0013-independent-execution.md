# I013 — Independent model execution architecture (#33)

## Goal

Remove the inherited Forge Runtime integration and establish a new, independently justified execution design. Preserve the existing direct SolidCraft controls and historical qualification evidence. Build the new execution capability in small independently tested libraries, not by porting the old Runtime.

## 1. Decisions withdrawn

I010 selected the old Runtime facade; I011 merged it (8b932d608f26ad2e43a4d49c2b4ff82585852511). I012 (#29), I012a (#31) and the related cache experiment (#32) are experimental evidence, not the product direction. No merge of those branches as they stand. Do not copy their Runtime adapter, guest, ABI, artifact acquisition or optimized model profile. Neither CPython nor RustPython nor Wasmtime is selected as product technology.

## 2. Establish the baseline

Exact pre-I011 base: fa7d5d09fe8fd1214febc14f644ef5f0962eae8d. Audited DEV: 56c20ab474ddacac57a10415efc613f6bcb4d3ff. The comparison contains 28 paths, including I011 history. The three commits after that base comprise I011 integration and its documentation. Restore the pre-I011 product and build/verification paths in a forward commit, using the existing lock from that exact baseline, not a manually edited lock or a history reset. Preserve the historical I010/I011 documents and reports; mark their decisions withdrawn in the plan. Check the precise file inventory against the comparison before restoring anything.

| Area | Action |
| --- | --- |
| Cargo manifest/lock, feature/example, model_runtime | Remove inherited integration; restore prior resolved lock |
| GUI, connection, SolidCraft and main | Restore direct control baseline; retain I007/I009 semantics |
| CI/runtime task, guest retrieval and verification | Remove Runtime-specific tasks, permissions and inputs; keep ordinary build, test, GUI, control and performance |
| I012 editor and I012a workspace | Review separately; do not merge stacked branches wholesale |
| DHF | Preserve earlier results, add correction |

Requalification: normal locked build and tests, GUI smoke, direct SolidCraft control and geometry on Linux and Windows; dependency changes also require the existing performance scope. No Runtime download, build, feature or Git dependency in the active product/CI graph, including transitive dependencies. Check Cargo metadata/lock and exact restored source identities. Historical documents may mention the old dependency. Do not weaken existing regression checks to pass the change.

## 3. Lessons from the previous work

Sources: the pinned Runtime [API](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/blob/dbab968bc8585b8cf6a42dfb6933fabbd8b1f797/docs/api.md), [Change 0057](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/blob/dbab968bc8585b8cf6a42dfb6933fabbd8b1f797/docs/changes/0057-cargo-consumer-footprint.md), [Change 0064](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/blob/dbab968bc8585b8cf6a42dfb6933fabbd8b1f797/docs/changes/0064-consumer-contract.md), [I010](0010-python-execution.md), [I011-04](../reports/I011-04.md) and [I012a-01 on PR #31](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/62728a26280c34c32f4f20d623f13983cf3a579a/docs/dhf/reports/I012a-01.md). This is an initial document/evidence audit, not a complete old source-code audit.

| Observation | Lesson |
| --- | --- |
| Old facade separates generic execution from CAD authorization; native callback cannot be interrupted by a VM epoch | Keep CAD command ownership outside the evaluator; bound native I/O independently |
| Fresh execution state, ordered diagnostics and no native fallback | Test state reset and distinguish errors; do not silently retry |
| Paired host, guest, ABI, Forge revision and artifact provenance | Reproducibility matters; do not assume that a multi-artifact ABI is necessary |
| Change 0057: external library outputs 536.52 MiB Linux (not final binary size), standalone host 19.36 MiB plus guest ~28.47 MiB | Measure actual dependency, binary and distribution costs separately |
| I011 DEV Linux: 63.342 s ordinary cold build, 242.522 s runtime consumer build, 18.389 s CAD runtime load, 1.143 s CAD run | Runtime build and initialization are distinct costs; do not optimize ordinary builds as a substitute |
| I010 CPython arithmetic fixture: median 12.518 ms new process; 6.313 ms no-op | Keep this as a reference only; not a CBPF workload or sandbox result |
| I012a GUI source edit: 1.361 s, only UI and app recompiled with existing matching target; cold split build 244.673 s | Separate crates can improve incremental scope but cannot remove the engine's cold compilation cost |

## 4. Minimal requirements and tests

The initial scope is trusted local source only, Linux first. No GUI, CBPF, CAD connection or sandbox claim.

| ID | Input / condition | Expected result and test |
| --- | --- | --- |
| EX-01 | Fixed arithmetic source, dimensions 20,30,40 | Structured output exactly [20,30,40], volume 24000; automated assertion |
| EX-02 | Invalid syntax, then explicit runtime error | Distinct diagnostic outcomes; no successful result |
| EX-03 | Valid input after failure | Correct output; no stale error or previous run state |
| EX-04 | Fixed source changes a global; next independent run reads it | Prior run state does not leak unless explicitly designed and documented |
| EX-05 | Fixed non-terminating experiment | Deadline enforced and execution stopped, resource cleanup verified; no claim of general untrusted-code containment |
| EX-06 | Oversized output and malformed result | Bounded capture, explicit failure; no successful result |
| EX-07 | Standalone test of candidate | No GUI/CAD/runtime dependency; inspect Cargo metadata and run only its package tests |
| EX-08 | Identical workload repeated | Report cold build, warm unchanged, source-edit build, binary size, startup, first and repeated run timings, toolchain/runner/cache state; no invented speed target |

Later: actual CBPF imports, structured requests to a synthetic CAD handler, independently authorized real CAD commands on the existing worker, actual geometry and preservation of the original document, then editor integration. Distribution on Windows and untrusted execution need separate acceptance. Security requirements must include filesystem, process, network, resource limits and cancellation; interpreter language restrictions alone are not a sandbox.

## 5. Technology investigation (no winner yet)

| Candidate | Why investigate | Key question |
| --- | --- | --- |
| Installed CPython process | Existing measured reference; Rust std process primitives | Dependency installation, bounded IPC, process/descendant cleanup, portable distribution |
| Embedded CPython | Actual Python semantics in-process | Native dependencies, GIL, lifetime/reset, interruption and packaging |
| Embedded RustPython | Rust integration without native Python distribution | CBPF compatibility, dependency cost, state and cancellation |
| Independent WASM approach | Potential isolation primitive | Actual interpreter/guest, host compile/load costs, permissions and native callback deadlines |

Do not build all four simply to populate a table. First inspect actual CBPF execution requirements and old implementation failure modes; identify a small experiment and justify any dependency before adding it. Use I010 as the reference rather than rebuilding an identical test solely to obtain a new number. Compare identical workloads; do not compare a bare arithmetic process to the previous CAD callback runtime as a speedup.

## 6. Application boundaries

Logical owners: thin application, UI/editor, application coordination, TCP control, independent model execution. Core owns CAD authorization and command coordination; neither UI nor evaluator owns the socket. Keep the existing worker behavior. Independently validate the I012a control/UI separation without its model-runtime dependency. No crate scaffold for a component that does not yet need code. One workspace/lock; standard Cargo; no extra framework or wheel build for simple tools. Measure unaffected-crate reuse and final link cost.

## 7. Integration order

I013a: baseline recovery and qualification. I013b: complete source/requirements audit and select the smallest independent experiment. I013c: implement and qualify that experiment. Each part uses a numbered change/report, exact branch and evidence. Later model integration is not approved by arithmetic alone. Do not select an execution engine, copy the old host/guest, or add editor/parameter/Assistant functionality during baseline recovery.
