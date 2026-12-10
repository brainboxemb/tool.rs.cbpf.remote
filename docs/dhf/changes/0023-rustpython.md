# I023 — Embedded RustPython (#66)

## 1. Purpose

Remote must execute CBPF models using RustPython embedded in the application. The maintainer rejected the external CPython distribution. CPython may remain in independent reference tests, but it is not a product dependency.

## 2. Change and requirements

### Product requirements

- The Windows product must consist of one self-contained `cbpf-remote.exe`. RustPython, the required Python standard library and CBPF must be available within that executable.
- The user must not install Python, supply a CBPF checkout, configure interpreter paths or manage a separate runtime directory.
- Remote must connect directly to an installed SolidCraft desktop. The CAD connection must have a single owner.
- Model execution must not freeze the interface. Errors must be reported clearly, and execution must have a defined timeout and recovery behavior. A timeout does not imply that a CAD write has been undone.
- Preserve automatic connection discovery, native Windows file dialogs and operation without a visible console window.
- Do not use Forge Runtime, Wasmtime or an automatic fallback to CPython.

### Implementation choices and their status

RustPython 0.6.1 was selected for the initial compatibility experiment. The experiment used the actual CBPF library and existing native callback interface.

The separate `cbpf-model-worker.exe`, executable-relative `runtime/` directory and ZIP containing the application and runtime resources were implementation choices introduced during I023. The maintainer explicitly rejected that delivery design on 9 December 2026. **These choices are withdrawn as product requirements.** They describe the historical implementation only.

The replacement execution boundary and resource-loading mechanism are described in I026. Do not select a process or threading mechanism merely to preserve a build benchmark. [I026 (#76)](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/76) records the correction.

Public redistribution rights for CBPF still need to be established.

## 3. Acceptance criteria

- The pinned CBPF source loads and produces the expected ModelIR. The actual native callback matches the CBPF reference.
- Invalid source and rejected callbacks produce errors. A subsequent valid model executes successfully.
- An observed infinite Python loop is stopped within the defined timeout. The interface remains responsive, and the next run succeeds.
- Actual Linux and Windows CAD verification measures the expected geometry and confirms that earlier documents and source files remain unchanged.
- The Windows product runs after copying only the EXE to a clean directory, with no packaged companion executable or resource directory and no installed Python dependency. SolidCraft is the separate installed CAD application.
- The exact deliverable has a test report with individual test cases, expected and actual results, pass/fail/skip status, environment and executable identity. A green CI summary or iteration report alone is insufficient.
- Measure build and model execution times separately. Do not assume the previous separate-worker build timings will apply to the corrected architecture.

## 4. Status and verification history

**Historical implementation:** I023 was integrated and passed automated tests for the separate-worker package. This is valid evidence for that implementation, not acceptance of the single-EXE product.

**Maintainer decision:** The package was rejected; it is no longer a user acceptance candidate. I026 subsequently delivered and qualified the single executable with its executable-specific test report. See [I026](0026-single-executable.md). See [I023-01](../reports/I023-01.md), [I023-02](../reports/I023-02.md) and [I023-03](../reports/I023-03.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0023-rustpython.md).
