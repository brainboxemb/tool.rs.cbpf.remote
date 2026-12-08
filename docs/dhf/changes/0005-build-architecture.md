# I005 — Build, CI and integration architecture

Issue #13. Design change only. See [Build and CI architecture](../../architecture/build-ci.md).

## Purpose

Use the same build module locally and on hosted runners. Keep build, verification and performance measurements separate. A DEV run must not block work on the next PR. A report-only commit must not launch product tests or cancel useful evidence.

## Scope

Document the current problems, permanent configuration, work selection, execution order, PR/DEV/main policy, evidence, and the integration lifecycle. Update the development plan. Do not change Rust, dependencies, the workflow or execution code in this design step. The current build instructions remain valid until the implementation lands.

## Acceptance

- The architecture specifies file ownership, explicit task dependencies, defaults and precedence, including local use.
- It defines how document-only changes, ordinary code changes, CAD changes, build changes and stable promotion are checked.
- It defines what allows a PR merge, when a next branch may start, what happens if DEV fails, and when a report is final.
- It states which parts of CBPF library and catalog conventions are reused and which are not.
- A follow-up implementation has executable acceptance cases and no new framework or standalone scripts.
- I004 evidence is preserved; no result is inferred from cancelled runs.

I006 is the proposed implementation of this design. Product work resumes after the build process is implemented and verified.
