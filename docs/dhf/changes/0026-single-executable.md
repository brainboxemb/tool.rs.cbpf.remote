# I026 — One executable for the CBPF workbench (#76)

## 1. Purpose

Deliver the usable base workbench as one Windows executable. Keep the existing editor and the already qualified CBPF and SolidCraft paths. The rejected I023 package is not the product.

## 2. Change and requirements

Use the current workbench and the qualified I024 tab and I025 source-transfer candidates. Do not design another interface. The old workbench remains the visual and functional reference.

The implementation links RustPython into the application, using the upstream frozen standard-library and frozen-module support for CBPF. Pin the source as a build-only Git submodule. Do not copy library files into the product folder or modify CBPF. Use the same executable in an internal model-execution mode, retaining the already tested bounded process supervision and CAD ownership. This retains a way to terminate a stuck Python run without asking the user to manage a separate worker program. The same-executable mechanism passed the integrated automated checks.

Keep CPython only in reference tests. No separate product worker, resource directory, fallback or runtime installation. Use the existing native dialogs, automatic connection and editor state. Remove the old worker executable target and its package builder from the product path. Move its actual model parity, failure and timeout tests to the application executable; do not compile a second RustPython executable just for qualification. The first base application supports new Box, Sphere and Cylinder; other operations must report unsupported rather than pretend to work.

## 3. Acceptance criteria

- The exact Windows executable starts and runs models from a clean directory without companion executable, Python source library or configured interpreter. The test-only software OpenGL driver may be installed by CI separately for GUI testing and is not shipped.
- The application loads and executes the pinned actual CBPF library. Model source is transferred through the bounded existing stdin protocol. The same executable must pass callback parity, timeout and recovery checks; do not infer these from the previous worker.
- Native discovery, Box/Sphere/Cylinder, large source, unsaved editing and two independent tabs pass existing real CAD verification on both platforms. Preserve source files and previous CAD documents.
- Provide individual expected/observed results, pass/fail/skip status, environment, exact executable hash and evidence in a separate test report. Do not offer a failed or incomplete build.
- Measure incremental build and relink with the new linked product. Do not reuse the former GUI-only benchmark as proof.

## 4. Status and verification history

The previous two-executable delivery was rejected. I026 passed PR and permanent DEV checks on both platforms. On 10 December 2026 the maintainer confirmed the Windows ZIP works. Deliver one EXE inside the ZIP, with its test report and evidence. Incremental build measurements, comprehensive manual GUI acceptance, signing and public redistribution rights remain open. See [I026-01](../reports/I026-01.md) and [DEV verification](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48393971166).
