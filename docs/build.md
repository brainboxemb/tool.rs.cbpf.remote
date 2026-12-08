# Build and performance

Use standard Cargo with the committed lockfile. Debug builds are the development baseline.

```sh
cargo build --locked --timings
cargo build --locked
cargo test --locked
cargo run --locked
```

The CI workflow runs these builds, tests the binary and uploads it with command timings. The first build starts without a project target cache. The second uses the same runner target directory. The module also measures a temporary source edit and restored-source build. It does not measure cross-run caching.

Record setup, compile, test, executable check, upload and total CI time in every [DHF report](dhf/reports/README.md). Compare the same platform, toolchain, build profile and cache state. The goal is a usable development build within five minutes, not a guarantee.

Initial measured baseline: [I001-01](dhf/reports/I001-01.md).

## GUI

The development executable uses OpenGL 2.0 or later. Linux X11 requires libxkbcommon-x11-0 and an OpenGL driver; the hosted test uses Xvfb with software GL. The Windows hosted GUI test uses a checksum-pinned software OpenGL DLL in a temporary folder, not in the distributed application. Report its download/setup time separately from Rust compilation.

## Run the CI checks locally

From the repository root with Python 3.12:

```sh
python -m pip install ./modules/ci
python -m unittest discover -s modules/ci/tests
python -m buildctl
```

The root ci.yml defines permanent branch roles, module roots, build tasks and settings. The module owns its metadata in modules/ci/ci.yml. A root build.yml selects work for an exact temporary branch:

```yaml
schema: 1
branch: issue/123-example
modules: [ci]
tasks: [build, test]
```

This example builds and tests without the GUI check. Missing or stale selection, dev/main and PRs to main run all tasks. CI module unit tests always run. The current project has one tooling module; no generic module discovery is needed. Its impact and watch metadata are reserved for later automatic selection; they do not currently drive selection. The resolved selection is recorded in build-evidence/build-plan.json. A partial selection is not complete qualification; use all tasks for final integration. The module uses ordinary Cargo commands and the installed graphics driver. Hosted CI passes --ci to prepare its test-only driver. Ordinary development can still use cargo build and cargo test directly. An existing target directory is not a cold build.

## SolidCraft connection check

`cbpf-remote --solidcraft-check PORT TOKEN_FILE` reads the existing desktop document state directly over TCP. It does not start SolidCraft or use MCP. The control task downloads the checksum-pinned SolidCraft 0.57.0 desktop package in CI, starts an isolated test window, and checks the actual binary. Local full checks require SOLIDCRAFT_DESKTOP pointing to the desktop executable. For focused development use a matching build.yml with tasks: [build, test]. Report desktop setup and request times separately from Cargo.

## First CAD model

`cbpf-remote --solidcraft-box PORT TOKEN_FILE` creates a 20 × 30 × 40 mm box in a new tab in the running desktop. It leaves the tab open and unsaved. On failure it stops without retrying, rolling back or closing the tab. The control task verifies the actual model and the original document independently.
