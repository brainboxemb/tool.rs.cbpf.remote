# I008 — Separate build, CI and verification modules (#21)

## 1. Purpose

Align the tooling with the other CAD repositories and make each responsibility independently testable.

## 2. Change and requirements

| Module | Responsibility |
| --- | --- |
| `modules/build` | Compile with Cargo and measure commands. |
| `modules/verification` | Run product tests, dependency checks and real GUI/CAD checks. |
| `modules/ci` | Resolve configuration, select tasks and run them. |

Each module has its own configuration, package metadata, source and tests. Verification depends on build; CI depends on both. Use one orchestration entry point, `python -m cbpf_remote_ci`.

A lightweight Linux planner selects tasks and platforms. Routine development checks may run on Linux only; Windows-specific, shared-tooling and stable-release changes require appropriate Windows checks. An exact branch override may add work but cannot remove required checks. TCP stubs test transport behavior without SolidCraft; actual geometry requires the real desktop.

## 3. Acceptance criteria

- Install and run all three modules through the same entry point locally and in CI.
- Retain the existing 30 tooling tests and add metadata and dependency checks.
- Demonstrate documentation-only, focused Linux, explicit CAD/Windows and stable/full selection. Do not install SolidCraft for stub-only checks.
- The existing product, GUI, authenticated connection and box checks pass on both platforms without changing product Rust or dependencies.

## 4. Status and verification history

Historical tooling change. See [I008-01](../reports/I008-01.md), [I008-02](../reports/I008-02.md). Later selection policies are described in the build architecture.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0008-module-layout.md).
