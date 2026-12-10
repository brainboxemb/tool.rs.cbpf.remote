# I019 — Investigate a prepared build environment (#48)

## 1. Purpose

Reduce ordinary development build and test time. The target is less than ten seconds inside a prepared environment; measure total hosted feedback separately.

## 2. Change and requirements

Investigate the existing SolidCraft container and a separate Remote build image. Ordinary Rust builds must not acquire SolidCraft. The Remote image contains the pinned toolchain and locked external dependencies; changing application source is mounted at build time.

Use standard Cargo fingerprints and compiler-artifact freshness to demonstrate reuse. Do not copy application sources into the dependency image or introduce another cache framework. Keep native Windows and actual desktop qualification independent.

Compare the normal and compact CI-only profiles. Removing debug symbols from the prepared image must not change native debug builds or disable assertions.

## 3. Acceptance criteria

- Record image transfer and startup, tool inventory, image construction, actual Cargo build/test and total job time separately.
- A fresh runner performs locked offline build/test with real mounted source and reuses external compiled artifacts.
- The actual prepared build/test meets the ten-second objective before that claim is made. Do not claim the same for total CI duration unless measured.
- Existing product and real CAD verification remain unchanged.

## 4. Status and verification history

The experiments demonstrated less than ten seconds for Cargo build/test in the prepared environment, not for total hosted CI. I019b integrates the selected image. See [I019-01](../reports/I019-01.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0019-prepared-environment.md).
