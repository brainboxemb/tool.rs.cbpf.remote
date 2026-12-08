# I002 — First desktop window

Issue #3.

## Purpose

Add a small desktop window and measure the cost of the GUI library. Remote does not render CAD geometry; SolidCraft does that.

## Implementation

Use eframe 0.37.0 with default features disabled. Enable Glow (OpenGL), default fonts, X11 and Wayland. This gives us widgets for a later editor without adding wgpu. Use the same toolkit version as the existing Remote so we can compare build cost; do not copy the existing application. Native GUI libraries and a browser-based GUI were alternatives, but would add platform-specific work or a browser runtime. This is a candidate, not a proven best choice.

The default command opens a window titled CBPF Remote with Hello, world! and a Close button. The --hello argument retains the I001 command-line check. An explicit --gui-smoke argument opens the same window and closes after a later UI frame, so CI can check window creation and shutdown. It does not test physical interaction or pixels. Linux uses Xvfb with software GL; Windows uses the hosted desktop.

Keep one package and one Cargo.lock. No Python, WASM, CAD or additional rendering engine. Generate the dependency lock using Cargo, then commit it and use --locked for builds. A temporary lock-generation run is not qualification.

## Acceptance

- Both platforms compile, run the I001 integration test and open and close the actual GUI.
- The active Cargo dependency graph contains no wgpu, RustPython, Wasmtime or Cranelift. Count active packages on each platform.
- Measure cold build, immediate warm unchanged build, source-edit build, restored-source build, tests, GUI check, setup, artifact upload and total job time. The source edit is a temporary comment; restore the original bytes before testing and packaging.
- Retain the development executable, timing data and Cargo tree. Compare against I001. The five-minute target applies to a usable warm development build; record cold cost even when larger.
- A final report follows the merge and DEV check. If the GUI is too costly, document the result before changing toolkit or adding caches.

## References

[eframe 0.37.0](https://docs.rs/crate/eframe/0.37.0) documents Glow as an alternative to wgpu.
