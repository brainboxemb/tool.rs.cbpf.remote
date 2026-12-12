# I013 — Remove inherited Runtime integration (#33)

## 1. Purpose

Recover an independent Remote architecture after rejecting the inherited Forge Runtime design.

## 2. Change and requirements

Restore the pre-I011 product behavior in a forward change. Remove the inherited execution adapter, guest acquisition and dependency from the active product and CI graph. Preserve the existing direct SolidCraft connection and historical evidence.

Keep logical responsibilities separate: application entry point, UI/editor, application coordination, TCP control and model execution. The connection service owns the CAD socket. The evaluator does not.

Investigate the smallest independent execution experiment before choosing a product technology. Installed CPython, embedded CPython, RustPython and WASM were investigation options, not product commitments. Use the existing CPython reference where appropriate rather than repeating an identical experiment.

## 3. Acceptance criteria

- Restore the exact prior product/build scope and lock; retain historical change documents.
- Linux and Windows pass the locked build, tests, GUI and real direct-control geometry checks.
- The active product/CI graph has no old Runtime, guest download or inherited execution dependency.
- The next independent experiment verifies structured output, distinct failures, fresh state, recovery, timeout and bounded output without UI or CAD dependencies.
- Measure independent compilation and final linking; do not infer product security or performance from arithmetic alone.

## 4. Status and verification history

The I010/I011 Runtime decisions were withdrawn. Subsequent independent experiments are I013b/I013c; the maintainer's RustPython product requirement is recorded in I023. See [I013-01](../reports/I013-01.md) and [I013-02](../reports/I013-02.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0013-independent-execution.md).
