# I001 — First Rust application (#1)

## 1. Purpose

Create a minimal Rust program to establish a build-time baseline before adding libraries.

## 2. Change and requirements

Use one Cargo workspace and one lockfile. Do not add third-party libraries. The program prints `Hello, world!` and exits. Add an integration test and build the program on Linux and Windows. GUI, CAD, Python and Docker are outside this change.

## 3. Acceptance criteria

- Build and test with locked Cargo on both platforms.
- The program prints the expected text and exits with code 0. The lockfile contains only the application package.
- Record cold and unchanged warm builds, tests, setup, upload and job time separately. Record the merged commit and artifacts.

## 4. Status and verification history

Historical baseline. See [I001-01](../reports/I001-01.md) and [I001-02](../reports/I001-02.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0001-hello-world.md).
