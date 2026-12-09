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
