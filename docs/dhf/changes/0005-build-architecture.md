# I005 — Design the build and CI architecture (#13)

## 1. Purpose

Use the same build tools locally and on hosted runners, and avoid blocking development on unrelated checks.

## 2. Change and requirements

Define task ownership, dependencies, configuration precedence, changed-path selection, platform policy and PR/DEV/main integration in [Build and CI architecture](../../architecture/build-ci.md).

Separate normal builds from performance experiments and real desktop checks. Documentation-only changes must not cancel product qualification. This step changes documentation only.

## 3. Acceptance criteria

- The design explains file and task ownership, local usage, selection and failure behavior.
- It distinguishes routine code, CAD, tooling and stable-release checks.
- It defines merge prerequisites, independent DEV verification and final reporting. Cancelled runs do not count as passing evidence.

## 4. Status and verification history

Design step. I006 implements it and I008 refines module boundaries. See [I005-02](../reports/I005-02.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0005-build-architecture.md).
