# I002 follow-up — Simplify CI

Issue #6.

## Purpose

The workflow grew to include build measurements, driver installation and GUI test code. This makes the CI sequence hard to read. Keep these tasks in ordinary scripts that can also be run from a checkout.

## Change

- Keep platform selection, the sequence of commands and artifact upload in .github/workflows/ci.yml.
- Put Cargo builds, tests, measurements and the CLI check in scripts/build.ps1.
- Put GUI test setup and execution in scripts/test-gui.ps1. Install test prerequisites only when explicitly requested with -Ci. Local use checks the installed graphics driver.
- Keep one workflow, no new configuration file or framework. Preserve the existing checks, lockfile, app code and dependencies.
- Measure GUI setup separately from the GUI test. Keep successful application artifacts separate from failed test evidence.

## Acceptance

The workflow is readable without opening its scripts. Both Linux and Windows run the existing locked build, warm build, source-edit build, restored build, tests, dependency check, CLI and real GUI checks. The source and lockfile remain unchanged by the build. The Windows test driver remains outside the application artifact. Record build times and the DEV result after merge. I003 remains the next product change.
