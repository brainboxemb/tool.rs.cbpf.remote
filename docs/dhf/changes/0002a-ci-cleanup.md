# I002a — Simplify the CI workflow (#6)

## 1. Purpose

Make the workflow readable and allow build and GUI checks to run outside GitHub Actions.

## 2. Change and requirements

At this stage, move build measurements and GUI preparation into ordinary PowerShell scripts. Keep platform selection, the command sequence and artifact upload in the workflow. Install test prerequisites only for explicit CI runs.

This was an intermediate implementation choice. I002b replaces the scripts with the repository's Python module structure.

## 3. Acceptance criteria

- The same locked builds, measurements, tests and GUI checks pass on both platforms.
- Source and lockfile remain unchanged. The test graphics driver is not shipped with the application.
- Record GUI setup separately from GUI execution and retain failure evidence.

## 4. Status and verification history

Superseded by [I002b](0002b-module-ci.md). See the [I002 reports](../reports/README.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0002a-ci-cleanup.md).
