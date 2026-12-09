# I002 — First desktop window (#3)

## 1. Purpose

Open a Remote window and measure the cost of the GUI library. SolidCraft, not Remote, renders CAD geometry.

## 2. Change and requirements

Use eframe 0.37.0 with Glow/OpenGL, fonts, X11 and Wayland. Open a window titled CBPF Remote with a Close button. Keep `--hello`. Add `--gui-smoke` to open and close the real window automatically. Generate the lock with Cargo.

Use Xvfb on Linux and a checksum-verified software OpenGL driver beside a test copy on Windows. The driver is not part of the application. Do not add a CAD engine, Python or WASM.

## 3. Acceptance criteria

- The locked build, CLI test and actual GUI smoke pass on Linux and Windows.
- The active dependency graph contains no wgpu, RustPython, Wasmtime or Cranelift.
- Record cold, warm and source-edit builds; restore the original source before testing and packaging. Measure setup, tests and upload separately.
- Compare the GUI build cost with I001. The historical development target was a usable warm build within five minutes.

## 4. Status and verification history

The initial GUI checks failed because the hosted systems lacked the required graphics support. The test environment was corrected. GUI smoke is not a manual interaction or pixel test. See [I002-01](../reports/I002-01.md) and [I002-02](../reports/I002-02.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0002-gui-window.md).
