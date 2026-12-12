# I006 — Implement the build and CI architecture (#16)

## 1. Purpose

Implement I005 without changing product behavior.

## 2. Change and requirements

Use the same task functions locally and in CI. Root configuration defines permanent tasks; an exact branch selection may add checks. Use changed paths from the actual event commits, and select conservative full checks if reliable change information is unavailable.

Build the application once. Run performance measurements only when explicitly selected. Keep independent verification running when its prerequisites are available; a failed prerequisite blocks dependent work.

## 3. Acceptance criteria

- Resolver tests cover GUI, CAD, shared source, mixed paths, invalid/stale selections and DEV/main policy.
- Documentation-only changes do not build, download SolidCraft or cancel product CI.
- Failed builds block dependent tasks, and failed benchmarks restore source. Independent evidence is retained.
- Qualify the implementation on Linux and Windows and record PR/DEV evidence separately.

## 4. Status and verification history

Historical CI implementation. See [I006-02](../reports/I006-02.md) and the [architecture document](../../architecture/build-ci.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0006-build-ci.md).
