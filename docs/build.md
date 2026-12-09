# Build and performance

Use standard Cargo with the committed lockfile. Debug builds are the development baseline.

```sh
cargo build --locked --timings
cargo build --locked
cargo test --locked
cargo run --locked
```

The build task runs Cargo once. The performance task, when selected, measures the warm unchanged build, a temporary source edit and the restored source. The build plan records whether a target directory existed. Hosted CI uploads the plan, results and available executable. Do not compare a cold build to an existing-target build.

Record setup, compile, test, executable check, upload and total CI time in every [DHF report](dhf/reports/README.md). Compare the same platform, toolchain, build profile and cache state. The development target is a build and relevant tests within 10 seconds in a prepared environment. Total hosted feedback includes runner, checkout, setup and upload, and must be measured separately.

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
python -m cbpf_remote_ci --tasks execution
python -m cbpf_remote_ci --tasks cbpf-source
python -m cbpf_remote_ci --tasks transport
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

The [architecture](architecture/build-ci.md) defines required hosted tasks. The local default is build,test,transport or the exact matching build.yml selection. Explicit local --tasks and --full take precedence. Hosted CI reads changed paths from the exact event base and checkout; unknown impact selects build,test,transport,execution,cbpf-source,gui,control on both platforms. Known source changes normally use Linux and run Rust tests including the existing TCP stub tests. A matching temporary-branch build.yml can add tasks and platforms. Explicitly add control for real SolidCraft geometry verification and windows for cross-platform checks. DEV ignores stale selections; release checks run all eight tasks. Documentation-only changes record a plan without product commands. All three module test suites run for code, tooling and selection changes. Hosted CI imports them directly from source via PYTHONPATH and installs only pinned PyYAML. Test-only tooling edits select no product tasks; performance is explicit or part of stable/manual full qualification. The lightweight Linux planning job starts only selected platform runners; documentation-only events finish on the planner. The workflow invokes the same module and does not cancel DEV runs when a report is pushed.

See build-evidence/build-plan.json, task-results.json and timings.txt for scope, reasons, task results and command times. The module records failed, skipped and blocked tasks. Ordinary development can still use Cargo directly. An existing target directory is not a cold build. Do not edit the benchmarked source concurrently with a performance run.

## SolidCraft connection check

`cbpf-remote --solidcraft-check PORT TOKEN_FILE` reads the existing desktop document state directly over TCP. It does not start SolidCraft or use MCP. The control task downloads the checksum-pinned SolidCraft 0.57.0 desktop package in CI, starts an isolated test window, and checks the actual binary. Local full checks require SOLIDCRAFT_DESKTOP pointing to the desktop executable. For focused development use a matching build.yml with tasks: [build, test] and platforms: [linux]. This includes Rust mock TCP server tests without desktop installation. Report desktop setup and request times separately from Cargo.

## First CAD model

`cbpf-remote --solidcraft-box PORT TOKEN_FILE` creates a 20 × 30 × 40 mm box in a new tab in the running desktop. It leaves the tab open and unsaved. On failure it stops without retrying, rolling back or closing the tab. The control task verifies the actual model and the original document independently.

## GUI connection

Start the Remote executable without arguments. Enter the SolidCraft loopback control port and the path to its token file, then choose Connect. Check reads the current document state on the same connection. Disconnect closes the socket. The window does not perform network or file I/O for the connection; the application owns a separate worker thread. Connection state means the most recent authenticated check succeeded, not a continuous heartbeat. See [I007](dhf/changes/0007-gui-connection.md) for the architecture. Both --solidcraft-check and --solidcraft-box use the same worker without a GUI. Connect, then select Create test box to create the fixed model. A typed result displays the new document and independently measured dimensions/volume returned by SolidCraft. Check refreshes the document state. On failure the command stops, reports the step, known document ID and safe reason, and closes the connection; an uncertain write is explicitly identified. No write is retried and no partial tab is automatically closed. See [I009](dhf/changes/0009-gui-cad-command.md).

The independent Python desktop verifier uses a 2 s TCP connect deadline and a 10 s reply deadline, logs each reference request duration, and never retries a write. This is separate from the Rust product's unchanged 2 s read/10 s model command deadlines. If the fixture fails, it retains the last 64 KiB of the desktop log with long hexadecimal identifiers redacted and any completed connection evidence. An unknown-target check passes only on an explicit matching refusal, not on a timeout or malformed response.

The real desktop fixture seeds one 5 × 6 × 7 mm body before the worker-based connection check and compares its geometry and revision across both the connection check and first-box regression. It uses one desktop process and one seeded original, not a second fixture startup.

## Independent execution experiment (I013c)

The app remains the default Cargo workspace member. Since I016b it uses the execution crate; the crate remains independently testable. Run `cargo test --locked -p cbpf-remote-model-execution -- --test-threads=1 --nocapture` with CBPF_TEST_PYTHON identifying an installed CPython 3.12, or use `python -m cbpf_remote_ci --tasks execution` to select the CI module's interpreter and verify the dependency graph. This task does not build the GUI or require an app binary. Source-only changes under crates/model-execution select it on Linux; its manifest and shared Cargo/tooling changes require the applicable both-platform checks. The experiment is not a product runner or sandbox. See [I013b](dhf/changes/0013b-execution-experiment.md).

## Independent SolidCraft transport library (I015)

`cargo test --locked -p cbpf-remote-control` tests the protocol only, without GUI, model execution or a real SolidCraft desktop. The `transport` CI task also checks the actual dependency graph. A transport production source edit selects transport and dependent app build/test; transport-test-only edits select only transport. Real desktop verification remains the separate `control` task. The fixed test box is an application verification fixture, not a feature of the transport library. Its existing CLI output and geometry checks remain unchanged.

## Real CBPF source experiment (I014)

`python -m cbpf_remote_ci --tasks cbpf-source` acquires the exact S125 public source revision in ci.yml into a temporary directory, then runs the explicit source test through the independent execution crate. No wheel or app build. Ordinary `execution` tests do not acquire CBPF. The real source fixture verifies full backend-neutral ModelIR, not native CAD geometry. Production execution changes select both tasks. Prioritize incremental builds and targeted checks; cold build is a reference measurement.

## Trusted real-model CLI (I016b)

`cbpf-remote --run-model PORT TOKEN_FILE PYTHON CBPF_CHECKOUT MODEL_FILE` uses an explicit installed CPython and CBPF source checkout. The model runs in a fresh process, and the sole-owner connection worker forwards the actual native commands into a new unsaved tab. The first supported operation is new solid.box; other commands fail explicitly. This is a trusted local pilot, not a sandbox or interpreter distribution. The combined fixture/source limit is 4096 bytes; no workspace import support yet. The control task verifies actual model geometry independently and shares the pinned source checkout with cbpf-source when both tasks run. No source download for ordinary transport tests.

## Trusted desktop editor (I017)

Start the ordinary binary, enter the SolidCraft control port/token-file path, connect, then enter the installed CPython executable and CBPF checkout in the editor. Open or type model source; Run sends the current text even if it has not been saved. New/Open require saving or explicit discard of changes. The first native operation remains new solid.box. File actions are local and synchronous, with the 4096-byte source limit; the combined adapter/source execution limit can be smaller. No multi-tab, project imports or sandbox yet. Full GUI/control verification opens a real Remote window and runs an unsaved edit against SolidCraft; independent measurement verifies the changed geometry and untouched source file. GUI and control share prepared driver and source checkout.

## Prepared Linux CI environment (I019b)

`containers/build/Dockerfile` builds compiler, CPython, external dependencies and locked external Rust artifacts, not product source or SolidCraft. `containers/build/image.json` pins the qualified GHCR digest and exact input blob IDs. Ordinary Linux application build/test scopes without desktop, CBPF source or performance checks select the image if inputs match. Other scopes and Windows use native runners. A stale input pin selects native fallback; image maintenance is separate from application runs. The image strips debugger symbols from the development/test profile, but preserves assertions; local native Cargo keeps the normal profile. Build and tests are the same module commands in both environments. Measure image pull and overall runner time separately. See [I019b](dhf/changes/0019b-prepared-ci.md).

## Maintain the build environment (I019c)

The separate Build environment workflow runs on trusted DEV build-input changes (recipe/context, Cargo manifests and lock, toolchain/Cargo config, build-script inputs) or explicit manual dispatch on DEV. It skips construction if the checked-in qualified pin still matches. It publishes a candidate and verifies it by digest on a fresh runner using real mounted source, offline Cargo and compiler-artifact fresh flags. Only a green qualification produces the candidate `image.json` artifact; review and commit that pin separately. Do not automatically replace the existing pin. Normal product or documentation changes never build or publish the image. Native fallback remains available when inputs are stale. A manual dispatch requires the workflow to be available on the repository's default branch.

## Lean prepared build image (I020)

The build image omits graphical runtime/drivers and C++ frontend, and retains the minimal Rust toolchain, gcc/linker, Git, Python, locked crate archives and compiled external dependencies. Extracted Cargo registry sources are reconstructed offline from archives; do not remove the archives. The prepared CI-only dependency profile uses opt-level=s and one codegen unit for external packages, keeping assertions and overflow checks; local workspace code is unoptimized. Native development/release profiles remain unchanged. Independent maintenance uses standard Buildx OCI zstd compression (level 10, forced) and records compressed registry layer sizes and contents; it never constructs the image during an ordinary product build.

## I021 Windows workbench repair

Launch the GUI executable by double-clicking; the Windows GUI subsystem does not allocate a console. CLI verification uses redirected output, and Python console children run without a visible console. File > Open and Save As open the Windows file chooser; cancel leaves the model unchanged. New/Open require saving or explicit discard of dirty text. Linux has an explicit path dialog for now. Use Settings for connection and execution configuration; source and Run output occupy the main window. Ctrl+N/O/S are supported. Window close protects unsaved source. This remains a single-buffer trusted-source pilot, not the previous full multi-tab product. Manual acceptance of native dialogs and visual layout is required in addition to automated worker smoke tests.

## I022 Windows portable preview

Use the artifact CBPF-Remote-Windows-x64-preview from a green Windows control/GUI qualification. Extract all files, launch the executable, open the included example, Connect and Run. CPython and pinned CBPF source are packaged beside the executable and automatically selected. SolidCraft 0.57.0 remains an installed CAD host; enable its control channel. The port and token path are discovered from its per-user current.port file. Manual connection/runtime overrides are advanced only. No token is shipped. This is a trusted-source project preview, not a public release. The package is verified after ZIP relocation with system Python removed from PATH; the software OpenGL test driver is not shipped. Ordinary build-only checks do not build the preview.
