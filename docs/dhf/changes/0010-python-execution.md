# I010 — Investigate Python execution (#24)

## 1. Purpose

Measure a simple Python workload and investigate possible ways to execute CBPF source from Rust.

## 2. Change and requirements

Run fixed arithmetic fixtures with the installed CPython 3.12 interpreter. This is a reference measurement, not a product interpreter or sandbox.

Review the existing Forge Runtime interface and its interpreter and WASM options. Keep execution independent of the GUI and CAD connection. Compare like-for-like workloads; distinguish arithmetic from CAD execution.

The reference test uses `tests/python_reference.rs` and Python's isolated command-line options. Test exact JSON output, syntax and runtime errors, missing executable, and a 100 ms timeout of a controlled sleeping child. Normal cases have a five-second deadline. Stop and reap the child on timeout. No arbitrary user source or descendant processes are covered.

## 3. Acceptance criteria

- The fixed fixture returns [20,30,40] and volume 24,000; all error cases are distinguishable.
- Record first and ten subsequent process launches, five no-op launches, interpreter version and binary size. Record build time separately.
- The Linux reference test runs without GUI/CAD or new Rust dependencies.
- Document the proposed next execution interface and its limitations before introducing product dependencies.

## 4. Status and verification history

The reference test passed. The historical choice to reuse Forge Runtime in I011 was later withdrawn by I013. CPython remains reference-only. See [I010-01](../reports/I010-01.md) and [I010-02](../reports/I010-02.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0010-python-execution.md).
