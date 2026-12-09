# I008 — Align build, CI and verification modules (#21)

## Goal

Use the same module boundaries and project-specific Python package naming as the existing CAD repositories. Correct the tooling layout before adding more product functionality.

## Design

| Module | Package | Owns |
| --- | --- | --- |
| build | cbpf_remote_build | Cargo compilation, performance rebuilds, measured commands and timing records |
| verification | cbpf_remote_verification | Product tests, dependency checks, CLI, GUI and real SolidCraft checks |
| ci | cbpf_remote_ci | Root configuration, event/path selection, task execution and evidence plan |

Each module has its own ci.yml, pyproject.toml, src and tests. Build has no dependency on CI or verification. Verification depends on build; CI depends on both. Install all three local packages in one pip command. The only orchestration entrypoint is python -m cbpf_remote_ci (local or --ci). No buildctl alias.

Keep the existing I006 behavior: five tasks, path policy, branch matching, failure handling and evidence filenames. Root ci.yml lists the three modules; matching build.yml lists the same complete module set and selects tasks. Independent module tests can run via unittest discovery per module. This change does not add a separate module-selection engine. Each task remains owned by exactly one module; CI dispatches them, it does not implement them.

The old layout was introduced in I005/I006. The catalog and SCPF use separate build and CI modules; the previous Remote and Runtime also have a verification module. The new Remote uses that separation, not the old controller code.

## Acceptance

- All three packages install together; one shared entrypoint works locally and on hosted Linux and Windows.
- No buildctl package or current invocation remains. Historical DHF files retain their original commands.
- All existing 30 Python tests remain, in their owning modules; add tests for module metadata and package dependencies.
- Existing Rust, GUI, authenticated connection and box checks pass unchanged. No product Rust or dependency changes.
- A docs-only event still performs no Cargo or desktop tasks; it does not cancel a product DEV run.
- A focused build retains I006 scope, with no performance experiments unless selected.
- Record exact PR and DEV evidence and timings, compare with I007.

## Integration order

The former planned I008 CAD command becomes I009 (#20). Its design is preserved, with subsequent planned steps incremented by one. I001–I007 and their reports are unchanged. No CAD implementation is included here.
