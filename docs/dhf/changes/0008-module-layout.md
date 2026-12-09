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

Keep I006 task order, branch matching, failure handling and evidence filenames. Refine the automatic scope as described below. Root ci.yml lists the three modules; matching build.yml lists the same complete module set and selects tasks. Independent module tests can run via unittest discovery per module. This change does not add a separate module-selection engine. Each task remains owned by exactly one module; CI dispatches them, it does not implement them.

The old layout was introduced in I005/I006. The catalog and SCPF use separate build and CI modules; the previous Remote and Runtime also have a verification module. The new Remote uses that separation, not the old controller code.

## Development and platform policy

The existing Rust TCP mock servers are the first SolidCraft stub: they exercise the actual transport and worker without desktop installation. Extend them in I009 to cover the CAD sequence and failure outcomes. They do not prove CAD geometry. No general-purpose simulator is needed for I008.

| Event or change | Default scope | Platform |
| --- | --- | --- |
| Documentation only | Plan/evidence, no product commands | Linux |
| Selection or ordinary source change | Module tests; build/test when product source changes | Linux |
| GUI change | build/test/gui | Linux |
| Transport or model-command change | build/test (stub tests) | Linux |
| Explicit real CAD check | build/test/control | Linux, Windows when selected |
| Windows-specific source or shared build/packaging policy change | Relevant product checks | Linux and Windows |
| PR to main or product push to main | All tasks | Linux and Windows |

DEV uses the same path-based minimum as a development PR, not an automatic release test. A matching build.yml can add tasks and platforms but cannot remove required ones. A stale selection is ignored on DEV/main. A manual full run uses both platforms. Root ci.yml owns defaults, path rules and task definitions. Platform selection is resolved on one lightweight Linux planning job before creating the runner matrix. The same resolver is used by local and hosted execution. The planner must not compile, install a desktop or run product tests. The hosted runner validates its scope against the event and exact checkout. No extra Windows runner for routine Linux-only checks.

Changes in the build/CI/verification tooling retain full checks on both platforms for this migration; no routine performance task for product-only changes. For CAD acceptance, request control explicitly in the change PR; do not treat stub geometry as independent real desktop evidence. A failed stub or real check must fail the relevant run.

## Acceptance

- All three packages install together; one shared entrypoint works locally and on hosted Linux and Windows.
- No buildctl package or current invocation remains. Historical DHF files retain their original commands.
- All existing 30 Python tests remain, in their owning modules; add tests for module metadata and package dependencies.
- Existing Rust, GUI, authenticated connection and box checks pass unchanged. No product Rust or dependency changes.
- A docs-only event still performs no Cargo or desktop tasks; it does not cancel a product DEV run.
- A focused build runs on Linux only; stub-based checks do not install SolidCraft. Explicit CAD and Windows selections and main promotion are tested. Platform-specific minimums cannot be removed by build.yml. No performance experiments for routine product changes.
- Record exact PR and DEV evidence and timings, compare with I007.

## Integration order

The former planned I008 CAD command becomes I009 (#20). Its design is preserved, with subsequent planned steps incremented by one. I001–I007 and their reports are unchanged. No CAD implementation is included here.
