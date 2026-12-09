# I014 — Prove actual CBPF source loading (#37)

## Goal

Load a real qualified CBPF model from Python source using the independent execution candidate. Compare the complete ModelIR against CBPF's own qualified reference. No CAD commands, GUI or old Runtime.

## Experiment

Use CBPF S125 accepted source commit 543063d153e0f0b36a35adb1716dffb1efd66c16 (public repository brainboxemb/lib.py.cad.cbpf). The package has no runtime Python dependencies. Use its src directory directly, not a wheel or package installation. Run the existing trusted fixture executor with a small explicit adapter that inserts the pinned source path and calls Forge().load_model(source, filename=...).to_dict(). The CBPF user source is data to this adapter, not concatenated executable instructions. The adapter verifies its import came from that source tree. No global installation, sandbox claim, CAD or GUI.

Inputs: CBPF's own examples/absolute_box/model.py and expected-ir.yml, plus a second small Box source and invalid source. Compare full IR with the upstream JSON-compatible reference, exact box geometry for the second model, typed runtime diagnostic for invalid source and successful recovery. Record revision, checkout time, import, model load, serialization, total launch and output size. Keep 4096 byte limits; do not broaden them for a larger model in this experiment.

First use a branch-only temporary workflow for an explicit Linux experiment. It checks out the pinned CBPF source once and runs the single new integration test using ordinary Cargo. No app build, new dependencies or permanent workflow. Before merging restore existing workflow and arrange explicit source verification using the existing CI path; do not force CBPF checkout into ordinary arithmetic/transport checks. Retain the old fixture's tests. The final implementation must be based on the integrated I015 baseline and its Windows framing fix before acceptance.

## Acceptance

- Actual CBPF source imports from the exact selected checkout.
- Full absolute_box IR equals upstream reference; second distinct model succeeds; invalid source produces failure and subsequent model succeeds.
- Exact dependency graph remains independent of control and GUI.
- Record actual timings and sizes. Cold build only a reference; prioritize targeted feedback and actual functionality.
- No product interpreter selection, synthetic CAD callback, native CAD or editor integration yet.

## Experiment result and integration scope

First run 48316325599 loaded the correct full IR but failed because Rust JSON equality distinguishes 60 from 60.0. Compare identical keys, arrays and exact numeric values for the small fixture; no geometry tolerance. Run 48316499187 passed the complete source test, including the second model, invalid source and recovery. CBPF fetch/checkout 0.65/0.08 s; full test command 4.47 s. First launch 632.56 ms (import 435.93 ms); five repeated launches 212.70–216.84 ms (import 176.51–181.61 ms, load 0.66–0.72 ms, serialize 0.037–0.039 ms), reference IR 158 bytes. Uncontrolled filesystem cache. Loading itself is cheap; repeated import dominates. Do not select a persistent interpreter until native callback feasibility and state requirements are known.

Integrate the proven source test via a single explicit `cbpf-source` task in the existing CI. It uses the same package graph check and Cargo, fetches the pinned public source into a temporary directory, verifies exact commit, then runs the ignored integration test explicitly. Ordinary fixture tests and transport tests do not fetch CBPF. Production execution source edits and CBPF fixture edits require source verification; shared CI/Cargo changes and stable promotions include it. No separate workflow survives integration.

Owner requested real module directories, not one growing source file per crate. Split the execution implementation along its current responsibilities (process lifetime, bounded capture, typed errors, Python fixture adapter). Keep the existing public contract and all tests; no new dependencies. The source experiment remains verification, not a finished product model-loading API. Next functional milestone: a real CBPF native command crossing the process boundary to a synthetic Rust handler, then the existing SolidCraft worker.
