# I002 follow-up — Use the agreed CI module layout

Issue #8.

## Purpose

The previous cleanup moved workflow code into PowerShell scripts. This does not follow the existing CBPF and Forge repository rules. Remove the scripts and use Python modules.

## Change

- Keep the GitHub workflow limited to runner selection and ordinary module commands.
- Put permanent toolchain, action and platform settings in root ci.yml. Use build.yml only for an optional branch profile override. Do not add a build.yml when no override is needed.
- Keep the build code in modules/ci, with its own pyproject.toml, src and tests. At this size one module is enough. Use standard Cargo and Python subprocess calls, not the old Remote build controller.
- Keep the I002 build, test, dependency and GUI checks, exact Rust lockfile and test-only driver pin. Record each command and its duration.
- Update AGENTS.md to prohibit standalone scripts and to refer to the established configuration split.

## Acceptance

Linux and Windows pass the same I002 checks. Test configuration and profile selection independently. Confirm the application sources and Cargo.lock are unchanged. Report the PR and DEV build times and any failures after integration. No change to the application or its dependencies.


## Configuration correction after the catalog review

The maintainer referred to the CBPF catalog i004 review on 2026-12-08. Read [the EXP comparison](https://github.com/brainboxemb/2026-011-04.cad.cbpf.catalog/blob/exp/docs/dhf/architecture/i004-ci-comparison.md), [the DEV CI manual](https://github.com/brainboxemb/2026-011-04.cad.cbpf.catalog/blob/dev/docs/ci.md) and their actual root and module configuration. The EXP design is a proposal, not a production contract.

Use the established branch/modules/tasks work selection rather than a new profile-only syntax. Root ci.yml owns permanent branch roles, roots, allowed work and build settings. Each tooling module owns its ci.yml with id, kind, impact and watch where needed. A root build.yml selects work for its exact temporary branch; ignore stale selections and run the complete default on dev/main or a PR to main. Reject invalid matching selections. Record the resolved branch, selected tasks and whether all checks are selected. Partial work is not full qualification. I002 needs all three tasks (build, test, gui); select them for this PR. No model selection, catalog publication, extra module or dependency-discovery framework is needed for the current single module.

Acceptance adds tests for exact branch matching, stale selection, stable/permanent full fallback, invalid tasks and module metadata. Keep one execution path and existing GUI checks. Do not copy the catalog's experimental publication or qualification implementation.

## Accepted result

PR #9 merged at `4779a6298d45ac6f33d6188ec1dd298626adc06b`. Both platforms passed final PR 48134257881 and permanent DEV 48136141758, including all nine module tests and all three tasks. See [the post-merge report](../reports/I002-03.md) for measurements and limits.
