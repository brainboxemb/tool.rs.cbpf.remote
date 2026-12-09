# Build and performance

Use standard Cargo with the committed lockfile. Debug builds are the development baseline.

```sh
cargo build --locked --timings
cargo build --locked
cargo test --locked
cargo run --locked
```

The build task runs Cargo once. The performance task, when selected, measures the warm unchanged build, a temporary source edit and the restored source. The build plan records whether a target directory existed. Hosted CI uploads the plan, results and available executable. Do not compare a cold build to an existing-target build.

Record setup, compile, test, executable check, upload and total CI time in every [DHF report](dhf/reports/README.md). Compare the same platform, toolchain, build profile and cache state. The goal is a usable development build within five minutes, not a guarantee.

Initial measured baseline: [I001-01](dhf/reports/I001-01.md).

## GUI

The development executable uses OpenGL 2.0 or later. Linux X11 requires libxkbcommon-x11-0 and an OpenGL driver; the hosted test uses Xvfb with software GL. The Windows hosted GUI test uses a checksum-pinned software OpenGL DLL in a temporary folder, not in the distributed application. Report its download/setup time separately from Rust compilation.

## Run the CI checks locally

From the repository root with Python 3.12:

```sh
python -m pip install ./modules/build ./modules/verification ./modules/ci
python -m unittest discover -s modules/build/tests
python -m unittest discover -s modules/verification/tests
python -m unittest discover -s modules/ci/tests
python -m cbpf_remote_ci
python -m cbpf_remote_ci --tasks build,test
python -m cbpf_remote_ci --full
python -m cbpf_remote_ci --plan
```

The root ci.yml defines permanent branch roles, module roots, build tasks and settings. Each of build, verification and ci owns its metadata in modules/<name>/ci.yml. A root build.yml selects work for an exact temporary branch:

```yaml
schema: 1
branch: issue/123-example
modules: [ci, build, verification]
tasks: [build, test]
platforms: [linux]
```

The [architecture](architecture/build-ci.md) defines required hosted tasks. The local default is build,test or the exact matching build.yml selection. Explicit local --tasks and --full take precedence. Hosted CI reads changed paths from the exact event base and checkout; unknown impact selects build,test,gui,control on both platforms. Known source changes normally use Linux and run Rust tests including the existing TCP stub tests. A matching temporary-branch build.yml can add tasks and platforms. Explicitly add control for real SolidCraft geometry verification and windows for cross-platform checks. DEV ignores stale selections; release checks run all five tasks. Documentation-only changes record a plan without product commands. All three module test suites run for code, tooling and selection changes. The lightweight Linux planning job starts only selected platform runners; documentation-only events finish on the planner. The workflow invokes the same module and does not cancel DEV runs when a report is pushed.

See build-evidence/build-plan.json, task-results.json and timings.txt for scope, reasons, task results and command times. The module records failed, skipped and blocked tasks. Ordinary development can still use Cargo directly. An existing target directory is not a cold build. Do not edit the benchmarked source concurrently with a performance run.

## SolidCraft connection check

`cbpf-remote --solidcraft-check PORT TOKEN_FILE` reads the existing desktop document state directly over TCP. It does not start SolidCraft or use MCP. The control task downloads the checksum-pinned SolidCraft 0.57.0 desktop package in CI, starts an isolated test window, and checks the actual binary. Local full checks require SOLIDCRAFT_DESKTOP pointing to the desktop executable. For focused development use a matching build.yml with tasks: [build, test] and platforms: [linux]. This includes Rust mock TCP server tests without desktop installation. Report desktop setup and request times separately from Cargo.

## First CAD model

`cbpf-remote --solidcraft-box PORT TOKEN_FILE` creates a 20 × 30 × 40 mm box in a new tab in the running desktop. It leaves the tab open and unsaved. On failure it stops without retrying, rolling back or closing the tab. The control task verifies the actual model and the original document independently.

## GUI connection

Start the Remote executable without arguments. Enter the SolidCraft loopback control port and the path to its token file, then choose Connect. Check reads the current document state on the same connection. Disconnect closes the socket. The window does not perform network or file I/O for the connection; the application owns a separate worker thread. Connection state means the most recent authenticated check succeeded, not a continuous heartbeat. See [I007](dhf/changes/0007-gui-connection.md) for the architecture. Both --solidcraft-check and --solidcraft-box use the same worker without a GUI. Connect, then select Create test box to create the fixed model. A typed result displays the new document and independently measured dimensions/volume returned by SolidCraft. Check refreshes the document state. On failure the command stops, reports the step, known document ID and safe reason, and closes the connection; an uncertain write is explicitly identified. No write is retried and no partial tab is automatically closed. See [I009](dhf/changes/0009-gui-cad-command.md).

The independent Python desktop verifier uses a 2 s TCP connect deadline and a 10 s reply deadline, logs each reference request duration, and never retries a write. This is separate from the Rust product's unchanged 2 s read/10 s model command deadlines. If the fixture fails, it retains the last 64 KiB of the desktop log with long hexadecimal identifiers redacted and any completed connection evidence. An unknown-target check passes only on an explicit matching refusal, not on a timeout or malformed response.

The real desktop fixture seeds one 5 × 6 × 7 mm body before the worker-based connection check and compares its geometry and revision across both the connection check and first-box regression. It uses one desktop process and one seeded original, not a second fixture startup.

## Explicit Runtime consumer check (I011)

`python -m cbpf_remote_ci --tasks build,test,runtime` builds the feature-gated example and runs fixed CBPF source against a synthetic command handler. Set CBPF_RUNTIME_GUEST_DIR to a directory with the previously qualified forge_unified.wasm and unified-guest.json. Hosted CI obtains the pinned guest from upstream evidence, or qualifies a guest from the exact pinned upstream checkout. The default executable and ordinary tests do not compile the optional Runtime feature or download a guest. The example is not a CAD geometry test. The matching guest and manifest are included with the explicit verification evidence; the application does not acquire artifacts itself.

The Runtime task uses the explicit optimized Cargo profile `model` (opt-level 2, no debug information). It builds the consumer and the feature-enabled product, and tests its callback boundary. The combined runtime,control selection reuses the already verified guest and one SolidCraft desktop session for the centered CBPF model. The fixed command is `target/model/cbpf-remote --solidcraft-model PORT TOKEN_FILE GUEST_DIR`. The current product only accepts the qualified original guest hash; a locally rebuilt guest with different bytes needs a deliberate product identity change before real CAD verification. The ordinary debug product does not expose this command. No editor yet.

I012 uses `--solidcraft-models PORT TOKEN_FILE GUEST_DIR SOURCE_A SOURCE_B` for two source snapshots through the same worker. When runtime and gui are selected, the actual window check uses the feature-enabled executable. When runtime, gui and control all pass on Windows, the build environment creates build-evidence/windows-test.zip with the executable, matching guest, example, instructions and hashes. The ordinary build still does not compile the engine. This package is for maintainer testing only; no release promotion.

## I012a build correction (first stage)

The planner selects ordinary or Runtime-enabled before compilation. A Runtime selection builds the product and reference example in one Cargo command with the existing model profile. Rust tests use that configuration, including integration tests. CLI, GUI, CAD, packaging and optional performance measurements use the same executable. The Runtime verification task does not compile. Known tooling PRs use Linux build/test/runtime first; explicit final acceptance and full DEV infrastructure integration retain the other tasks and both platforms.
