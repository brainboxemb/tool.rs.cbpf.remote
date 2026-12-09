# Build and verification

Use the repository Rust toolchain, one workspace and its committed Cargo.lock. Run commands from the repository root.

## 1. Local Rust commands

| Purpose | Command |
| --- | --- |
| Feature-off application | `cargo build --locked -p cbpf-remote` |
| Communication only | `cargo test --locked -p cbpf-remote-control` |
| Feature-off workspace tests | `cargo test --locked --workspace` |
| Editor application with Runtime | `cargo build --locked -p cbpf-remote --features cbpf-remote/model-runtime` |
| Runtime-enabled workspace tests | `cargo test --locked --workspace --features cbpf-remote/model-runtime` |

Both configurations use target/debug; build the desired feature selection before running. Windows appends .exe. The selected dev profile uses level 0 and line tables for local crates, level 1 without debug information for dependencies, explicit level 0 for the two locked syn packages and level 2 for the Forge host and three Wasmtime packages. Cranelift codegen uses level 1. I012a measured this configuration on Linux; final platform acceptance remains separate.

The [application crate diagram](architecture/application-crates.md) defines dependency boundaries.

## 2. Shared local and hosted checks

Install only the external Python dependency using Python 3.12. Run the internal modules directly from source; no local wheels are required.

Linux shell:

```sh
python -m pip install --only-binary=:all: -r modules/ci/requirements.txt
export PYTHONPATH=modules/ci/src:modules/build/src:modules/verification/src
```

Windows PowerShell:

```powershell
python -m pip install --only-binary=:all: -r modules/ci/requirements.txt
$env:PYTHONPATH = 'modules/ci/src;modules/build/src;modules/verification/src'
```

Then use the same commands on either platform:

```sh
python -m cbpf_remote_ci --plan
python -m cbpf_remote_ci --tasks build,test
python -m cbpf_remote_ci --tasks build,test,runtime,gui
python -m cbpf_remote_ci --full
```

| Task | Action |
| --- | --- |
| build | One selected application build; also build reference example in the same command if runtime selected |
| test | Matching Rust package tests, dependency checks and CLI smoke |
| runtime | Verify guest and execute compiled reference example with stub callbacks |
| gui | Start and close the selected executable's actual window |
| control | Start one SolidCraft desktop and independently check connection/model geometry |
| performance | Deliberate same-command warm, GUI-edit and restored-source builds, before product checks |

The planner resolves ordinary or Runtime-enabled configuration, task scope and runner platforms. The Runtime check never compiles a second application. Local default build/test is feature-off; select runtime or gui for the feature-enabled editor. Hosted source-only checks select affected packages and reverse dependencies; shared configuration and full acceptance select all packages. Linux is the normal development platform. Select control for real CAD evidence and Windows for final platform acceptance. See [CI policy](architecture/build-ci.md).

```yaml
schema: 1
branch: issue/123-example
modules: [ci, build, verification]
tasks: [build, test]
platforms: [linux]
```

Root ci.yml is permanent policy; build.yml is exact temporary-branch selection. DEV ignores stale selections. Documentation-only events do not need a product runner. Do not copy the full qualification into every development iteration.

## 3. Run the application

For the feature-enabled editor, place the exact qualified forge_unified.wasm and unified-guest.json in a runtime directory beside the executable, or set CBPF_RUNTIME_GUEST_DIR to their directory. The application does not fetch guests. For local reference checks, set CBPF_RUNTIME_GUEST_DIR; hosted verification obtains the pinned upstream artifact and checks its hashes. The product accepts only the recorded exact guest identity.

Use SolidCraft 0.57.0 with its local control endpoint. Enter the port and token-file path, Connect, edit a Box and Run. See [Windows test](windows-test.md). The independent model and CAD workers are not called in the GUI frame. One new unsaved tab per successful run; existing documents are preserved. Failed writes are not retried or rolled back; a partial new tab can remain.

CLI checks:

```text
cbpf-remote --hello
cbpf-remote --solidcraft-check PORT TOKEN_FILE
cbpf-remote --solidcraft-box PORT TOKEN_FILE
cbpf-remote --solidcraft-model PORT TOKEN_FILE GUEST_DIR
cbpf-remote --solidcraft-models PORT TOKEN_FILE GUEST_DIR SOURCE_A SOURCE_B
```

The last two require the Runtime feature. The desktop verifier uses a 2 s TCP connect deadline and 10 s reply deadline; it independently seeds and measures an original document, then verifies each new model and revision. Negative checks require explicit refusal, not a timeout. Local control tests require SOLIDCRAFT_DESKTOP; hosted tests install the checksum-pinned desktop only when selected. The GUI uses OpenGL (Glow); Linux hosted window checks use Xvfb, Windows hosted checks use a verified software OpenGL driver.

Windows packaging verifies that the executable SHA-256 matches the real CAD evidence. Acceptance with runtime,gui,control produces build-evidence/windows-test.zip from the selected executable and matching guest. This is a development package, not a release.

## 4. Evidence and performance

Use [report guide](dhf/reports/README.md) for precise timing labels. The plan and package provenance use the Cargo profile name dev, with target_directory debug for the output directory. The runner records:

- build-plan.json: selected configuration, packages, checkout, runner, cache state and actual Python module import locations.
- task-results.json and timings.txt: checks and command durations.
- workspace-dependencies.json: verified crate boundaries.
- application-build.json and rebuild-check.json: actual compiled/fresh packages for explicit performance checks.
- cargo-timing.html, runtime-check.json and runtime-cad-check.json: compiler and model evidence when selected.

Compare the same scope, profile, platform and cache state. An existing target is not proof of cache reuse. Do not add nested fixture durations to their component steps. Do not change benchmarked source concurrently. Cold compile, warm rebuild, tests, cache restore/save, setup, artifact upload and job span are distinct.
