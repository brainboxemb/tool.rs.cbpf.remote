# I002b — Use the agreed CI module layout (#8)

## 1. Purpose

Align build tooling with the CBPF and Forge repository conventions instead of maintaining standalone scripts.

## 2. Change and requirements

Use Python modules, with source, tests, package metadata and module configuration. Keep GitHub Actions responsible for runner selection and ordinary module commands.

Root `ci.yml` defines permanent policy. A root `build.yml` selects modules and tasks for its exact temporary branch. Ignore stale selections and reject invalid matching selections. Do not copy catalog-specific publication or model-selection machinery.

## 3. Acceptance criteria

- Both platforms pass all existing build, dependency, CLI and GUI checks.
- Test module metadata, exact branch matching, invalid selections and stale-selection fallback. Record selected tasks and distinguish partial checks from full qualification.
- Application sources and Cargo.lock remain unchanged. Record PR and DEV evidence independently.

## 4. Status and verification history

PR #9 was merged and both-platform PR and DEV checks passed. See [I002-03](../reports/I002-03.md). The module structure was refined later in I008.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0002b-module-ci.md).
