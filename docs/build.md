# Build and performance

## Independent build tracks (I072)

Use `python -m cbpf_remote_ci --full` for the standard product and `python -m cbpf_remote_ci --tasks wasm` for the isolated engine. The latter builds the guest and tests host execution and actual CAD without building or launching Remote. The standard build does not link Wasmtime or build the guest. Hosted jobs have distinct track names and evidence artifacts. A secure product executable is a later integration, not delivered by the engine job.

Use standard Cargo with the committed lockfile. Debug builds are the development baseline.

```sh
cargo build --locked --timings
cargo build --locked
cargo test --locked
cargo run --locked
```

The build task runs Cargo once. I020a records compiler-artifact freshness and actual compiler diagnostics for builds and product tests in build-evidence/*-compiler.json and *-output.txt. On hosted jobs that use the runner rather than the prepared image, the standard Rust Cache action restores compiled external dependencies. The exact cache key, restore/save timings and hit are recorded by the action; Cargo freshness is the evidence of actual reuse. Do not confuse an existing target with a fully fresh dependency set. The performance task, when selected, measures the warm unchanged build, a temporary source edit and the restored source. The build plan records whether a target directory existed. Hosted CI uploads the plan, results and available executable. Do not compare a cold build to an existing-target build.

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

The root ci.yml defines permanent branches, module roots, dependency pins and runner settings. The CI package discovers module metadata, watch, impact and task ownership from modules/<name>/ci.yml. Build and verification functions own their commands. A root build.yml selects work for an exact temporary branch:

```yaml
schema: 1
branch: issue/123-example
modules: all
tasks: [build, test]
platforms: [linux]
```

The [architecture](architecture/build-ci.md) defines required hosted tasks. The local default is build,test,transport or the exact matching build.yml selection. Explicit local --tasks and --full take precedence. Hosted CI reads changed paths from the exact event base and checkout; unknown impact selects build,test,transport,execution,cbpf-source,gui,control on both platforms. Known source changes normally use Linux and run Rust tests including the existing TCP stub tests. A matching temporary-branch build.yml can add tasks and platforms. Explicitly add control for real SolidCraft geometry verification and windows for cross-platform checks. DEV ignores stale selections. Stable promotions run full tests for affected tracks only on Linux and Windows; shared or unknown changes select both. Manual CI dispatch selects standard, secure-engine, all, or performance. Documentation-only changes record a plan without product commands. All three module test suites run for code, tooling and selection changes. Hosted CI imports them directly from source via PYTHONPATH and installs only pinned PyYAML. Test-only tooling edits select no product tasks; performance is explicit, never an automatic part of hosted promotion or release checks. The lightweight Linux planning job starts only selected platform runners; documentation-only events finish on the planner. The workflow invokes the same module and does not cancel DEV runs when a report is pushed.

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

`python -m cbpf_remote_ci --tasks cbpf-source` uses the exact pinned CBPF submodule revision from ci.yml, then runs the explicit source test through the independent execution crate. No wheel or app build. Ordinary `execution` tests do not acquire CBPF. The real source fixture verifies full backend-neutral ModelIR, not native CAD geometry. Production execution changes select both tasks. Prioritize incremental builds and targeted checks; cold build is a reference measurement.

## Historical trusted real-model CLI (I016b, superseded by I023)

`cbpf-remote --run-model PORT TOKEN_FILE PYTHON CBPF_CHECKOUT MODEL_FILE` uses an explicit installed CPython and CBPF source checkout. The model runs in a fresh process, and the sole-owner connection worker forwards the actual native commands into a new unsaved tab. The first supported operation is new solid.box; other commands fail explicitly. This is a trusted local pilot, not a sandbox or interpreter distribution. The combined fixture/source limit is 4096 bytes; no workspace import support yet. The control task verifies actual model geometry independently and shares the pinned source checkout with cbpf-source when both tasks run. No source download for ordinary transport tests.

## Historical trusted desktop editor (I017, superseded by I023)

Start the ordinary binary, enter the SolidCraft control port/token-file path, connect, then enter the installed CPython executable and CBPF checkout in the editor. Open or type model source; Run sends the current text even if it has not been saved. New/Open require saving or explicit discard of changes. The first native operation remains new solid.box. File actions are local and synchronous, with the 4096-byte source limit; the combined adapter/source execution limit can be smaller. No multi-tab, project imports or sandbox yet. Full GUI/control verification opens a real Remote window and runs an unsaved edit against SolidCraft; independent measurement verifies the changed geometry and untouched source file. GUI and control share prepared driver and source checkout.

## Prepared Linux CI environment (I019b)

`containers/build/Dockerfile` builds compiler, CPython, external dependencies and locked external Rust artifacts, not product source or SolidCraft. `containers/build/image.json` pins the qualified GHCR digest and exact input blob IDs. Ordinary Linux application build/test scopes without desktop, CBPF source or performance checks select the image if inputs match. Other scopes and Windows use native runners. A stale input pin selects native fallback; image maintenance is separate from application runs. The image strips debugger symbols from the development/test profile, but preserves assertions; local native Cargo keeps the normal profile. Build and tests are the same module commands in both environments. Measure image pull and overall runner time separately. See [I019b](dhf/changes/0019b-prepared-ci.md).

## Maintain the build environment (I019c)

The separate Build environment workflow runs on trusted DEV build-input changes (recipe/context, Cargo manifests and lock, toolchain/Cargo config, build-script inputs) or explicit manual dispatch on DEV. It skips construction if the checked-in qualified pin still matches. It publishes a candidate and verifies it by digest on a fresh runner using real mounted source, offline Cargo and compiler-artifact fresh flags. Only a green qualification produces the candidate `image.json` artifact; review and commit that pin separately. Do not automatically replace the existing pin. Normal product or documentation changes never build or publish the image. Native fallback remains available when inputs are stale. A manual dispatch requires the workflow to be available on the repository's default branch.

## Lean prepared build image (I020)

The build image omits graphical runtime/drivers and C++ frontend, and retains the minimal Rust toolchain, gcc/linker, Git, Python, locked crate archives and compiled external dependencies. Extracted Cargo registry sources are reconstructed offline from archives; do not remove the archives. The prepared CI-only dependency profile uses opt-level=s and one codegen unit for external packages, keeping assertions and overflow checks; local workspace code is unoptimized. Native development/release profiles remain unchanged. Independent maintenance uses standard Buildx OCI zstd compression (level 10, forced) and records compressed registry layer sizes and contents; it never constructs the image during an ordinary product build.

## I021 Windows workbench repair

Launch the GUI executable by double-clicking; the Windows GUI subsystem does not allocate a console. CLI verification uses redirected output, and Python console children run without a visible console. File > Open and Save As open the Windows file chooser; cancel leaves the model unchanged. New/Open require saving or explicit discard of dirty text. Linux has an explicit path dialog for now. Use Settings for connection and execution configuration; source and Run output occupy the main window. Ctrl+N/O/S are supported. Window close protects unsaved source. This remains a single-buffer trusted-source pilot, not the previous full multi-tab product. Manual acceptance of native dialogs and visual layout is required in addition to automated worker smoke tests.

## I023 embedded interpreter qualification

The `cbpf-source` task now runs the existing CPython reference tests and then the independent RustPython worker tests against the same pinned CBPF checkout. The embedded test build uses the named Cargo `worker` profile (opt-level=1, debug=0) and a separate explicit `embedded-python` feature selection. Compilation and test execution are recorded separately. No lock regeneration or extra workflow is required. Embedded worker and source-fixture edits select both Linux and Windows. Ordinary GUI-only checks do not select this task. The standalone embedded test uses a synthetic native handler, not a real SolidCraft session; no preview package is accepted by these checks alone.

## I023 product candidate

The normal app builds with `cargo build --locked`. The interpreter is not linked into the GUI. To build just the worker use `cargo build --locked --profile worker -p cbpf-remote-model-execution --features embedded-python --bin cbpf-model-worker`; neither command needs SolidCraft. The control task uses the same worker profile and pinned Cargo metadata, stages the actual app, worker, RustPython Lib, CBPF source and example, and validates the relocated ZIP inventory. The desktop verifier then checks real model execution and the unsaved editor in that relocated directory with no interpreter on PATH. The test-only software OpenGL driver is added after relocation and excluded from the archive.

The candidate CLI is `cbpf-remote --run-model PORT TOKEN_FILE MODEL_FILE`. The GUI requires no interpreter or CBPF checkout setting. Extract the complete bundle, start SolidCraft with its control channel enabled, open a model, Connect, then Run. File resources are located relative to the application executable; missing resources give an explicit error. No system Python fallback. The automatic connection is the default, with a manual override only for advanced connection use. Current geometry support is still limited to the qualified Box subset and 4096-byte source input, not a full catalog editor or sandbox. The candidate must pass both native platforms before preview publication. CBPF redistribution license provenance remains open.

The Windows runner retains the original bundle only after the relocated model and GUI checks pass. The ordinary CI uploads those contents as `cbpf-remote-windows-preview` only if its Windows job succeeds. The artifact is an internal qualification ZIP, not a public release; do not present it as accepted until both platforms pass.

## I018 primitive qualification

The candidate supports new Box (center or corner), Sphere and Cylinder operations from CBPF. The host checks supported native command names and keys; it never implements their geometry. Parameter and boolean operations remain unsupported. The control task verifies the existing absolute box and unsaved editor, then centered Box, pinned absolute Sphere and Cylinder from the relocated package, checks closed body, name, analytic volume/bounds, exact independent measurement and all previous documents. The pinned parameter_box example is used only for the negative check. The embedded source test compares actual Sphere and Cylinder native callbacks to the pinned upstream connector fixtures. Native decimal JSON replies use serde_json's float_roundtrip feature; the regression checks the previously observed cylinder mass value without weakening the geometric verification.

## I026 single-executable candidate

Run `git submodule update --init --depth 1` once after checkout or changing the CBPF pin. Build with ordinary locked Cargo. The build-only source is frozen into the interpreter using RustPython's own module support. No installed Python, resource directory, or second product executable is needed at runtime. The application starts its own internal model mode with redirected streams; it keeps the existing bounded execution and connection contracts. The earlier I023 bundle descriptions are historical and must not be used for delivery.

The full CI uses the exact application executable for frozen imports, pinned callback/IR parity and timeout/recovery, then independently copies it into an empty directory for native CAD checks. A separate copy may receive a test-only OpenGL driver. The report in build-evidence/TEST-REPORT.html and TEST-RESULTS.json ties individual results to the tested executable SHA256. A successful build alone is not delivery approval. Manual Windows dialogs/appearance and public redistribution rights remain separate. Build and relink times for this architecture must be measured independently; the historical I023 separate-worker benchmark is not applicable.

## Version-matched API reference

The existing product build checks the unchanged generated artifact at src/reference/modeling.json against provenance.json and the verified CBPF submodule revision before Cargo. Preserve its exact bytes on Windows via .gitattributes. A normal bare Cargo build without the verified revision marker leaves the reference browser unavailable; use the existing Python build module for a matched reference. Update provenance and the generated upstream artifact together with the CBPF source pin. No runtime network access or extra distribution file.

## I052 isolated model validation

`python -m cbpf_remote_ci --tasks cbpf-source` also builds the pinned RustPython/CBPF guest with `cargo build --locked` for `wasm32-unknown-unknown` and runs the explicit Wasmtime validation tests. The task installs that Rust target when needed, so it uses the native development runner, not the offline dependency-only image. `wasm-identity.json` and `wasm-validation.json` record guest identity and actual validation evidence separately from application and CAD results. I052 is not a product Run path and does not enable the Assistant.
