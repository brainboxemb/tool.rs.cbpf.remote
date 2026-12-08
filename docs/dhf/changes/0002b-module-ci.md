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
