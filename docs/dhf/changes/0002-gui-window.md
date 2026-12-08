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

## First build and GUI test failure

Run [48127143230](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48127143230) compiled both platforms and passed the command-line test, but both GUI checks failed. Linux lacked libxkbcommon-x11. Windows supplied OpenGL 1.1; Glow requires 2.0 or later.

| Measurement | Linux | Windows |
| --- | ---: | ---: |
| Cold build | 41.703 s | 68.674 s |
| Warm unchanged build | 0.099 s | 0.240 s |
| Source-edit build | 0.798 s | 2.136 s |
| Restored-source build | 0.707 s | 2.103 s |
| Tests | 0.281 s | 0.823 s |
| Active packages (including application) | 134 | 97 |

The lock contains 290 entries across targets and optional features. wgpu is listed there but not in the active Cargo tree on either tested platform. No runtime or compiler dependencies from the old Remote were active.

Install only libxkbcommon-x11-0 for the Linux GUI test. For the Windows test, use the SHA-256-pinned [Mesa llvmpipe x64 26.3.1](https://github.com/mmozeiko/build-mesa/releases/tag/26.3.1) OpenGL DLL next to an identical copy of the binary in a temporary directory. Do not install a system driver or include Mesa in the application artifact. Measure test setup separately. Normal Windows use needs a driver supporting OpenGL 2.0 or later; the hosted runner does not supply one. Keep the actual GUI acceptance check; do not skip it.
