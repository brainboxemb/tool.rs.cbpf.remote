# I010 — Investigate Python execution (#24)

## Goal

Establish the cost and interface of executing one small deterministic Python model script from Rust, without a SolidCraft desktop or GUI involvement. Decide how to reuse the existing Forge Runtime before integrating CBPF in I011.

## Existing foundations

| Approach | What exists | Constraint |
| --- | --- | --- |
| Installed CPython | Host Python 3.12 is already used by the build environment | Baseline only, trusted script, external process; not a sandbox or bundled interpreter |
| Forge Runtime embedded interpreter | Existing library with opt-in RustPython interpreter | Trusted-only; compile and binary cost must be measured before adding it |
| Forge Runtime isolated execution | Public Runtime::load/run, CommandHandler and EventSink with a paired trusted guest | Use an immutable qualified runtime/guest pair; no independent CAD schema registry or native fallback |

See the existing [Runtime API](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/blob/main/docs/api.md) and [previous Remote](https://github.com/brainboxemb/tool.cad.forge.remote). The old Remote has a fast profile that excludes interpreter, GUI and real CAD. It also has expensive optional interpreter/WASM paths. Do not copy its controller or add the heavyweight dependencies to this product merely to repeat an existing experiment.

## Investigation

1. Measure an installed Python 3.12 process running a fixed trusted script with a deterministic JSON result (for example box dimensions and their product, 24000). This is arithmetic, not CAD geometry.
2. Record process startup/repeated execution, output, exit status, missing interpreter, syntax error and runtime exception. Bound the fixed experiment; no arbitrary user or Assistant script input. Separate elapsed execution time from build time.
3. Review the existing Runtime probe/consumer measurements and public API. If additional direct consumer measurements are needed, use an explicit isolated build scope rather than changing the default application dependencies. Compare like-for-like where possible; distinguish historical results from new measurements.
4. Record the selected next interface and its implications for I011. The model execution service should be independent of GUI and CAD connection. For later Runtime callbacks, the consumer owns permissions and serializes commands on the existing CAD worker; it must respect callback deadlines. No shared socket or GUI calls.

No final execution technology has been selected. An installed-Python reference experiment is not a decision to ship a subprocess controller. The current dependency exclusions remain unless a numbered change explicitly revises them.

## Reference test contract

Keep this experiment in tests/python_reference.rs, outside the application. No new Rust dependency, CLI option, background service or CI task. The existing cargo test --locked runs it with the installed Python interpreter (python3 on Linux, python on Windows; CBPF_TEST_PYTHON may identify an alternate installed interpreter). Hosted setup already provides Python 3.12.

Run only fixed strings using Python -I -S -B -c. The success case calculates dimensions [20,30,40] and volume 24000 using Python arithmetic, then prints one JSON object. Verify the parsed result, exit code zero and empty stderr. Record one first launch and ten further launches (each is a new process, not a warm interpreter); record version, process durations and current Remote debug binary size. Record five additional no-op launches to distinguish basic process startup from JSON/import work. OS cache state is not controlled.

Negative cases: invalid Python syntax, deliberate RuntimeError, an absolute missing executable in a temporary directory, and a fixed 30-second sleep terminated after a 100 ms deadline. Normal fixed cases have a 5-second deadline. Poll the child, kill and reap it on timeout; output is small by construction. This is not a general process supervisor and does not accept user source, descendants or unbounded output. Report exact status and safe diagnostic markers; no permission or sandbox claim.

Print a single JSON evidence line to the test log using the standard output handle so successful cargo tests retain measurements. Use the existing Linux build/test selection; no changes to permanent CI, GUI or real CAD checks.

## Acceptance

- Fixed script produces exact structured data; syntax/runtime errors, missing interpreter and timeout behavior are observable.
- Start with Linux-only build/test and stub results, no real SolidCraft or Windows requirement for the initial experiment.
- Record exact interpreter, runtime revision/guest identity where applicable, commands, build cost, executable size and cold/warm execution measurements. No unsupported comparison or security claim.
- Document the proposed implementation boundary and a decision based on measured results before adding a new interpreter dependency.
- Preserve I009 and existing CI behavior. No general source editor, arbitrary untrusted execution, packaging or sandbox grant.

## Decision after the reference test

The Linux Rust test passed in [48257318702](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48257318702). Installed CPython 3.12.16: first arithmetic/JSON process 12.500 ms, ten further processes median 12.518 ms (12.474–12.548 ms), no-op process median 6.313 ms. Syntax and runtime errors exit 1, missing interpreter is NotFound, and the 100 ms timeout was reported after 101.491 ms with the child reaped. The full reference test took 0.30 s. The unchanged Remote debug binary was 228,168,832 bytes. These measurements do not measure CBPF model execution or a controlled cold-cache interpreter comparison.

Reuse the shared Forge Runtime's public `Runtime::load`, `Runtime::run`, `CommandHandler` and `EventSink` for the I011 experiment. Do not implement a second Python interpreter or a general subprocess runner in Remote. CPython remains a reference tool. The isolated runtime already supplies structured diagnostics, project-source input, resource limits and a callback boundary; the small CPython reference does not. This is a choice of integration direction, not a released product or sandbox claim.

Candidate for I011: exact qualified Runtime DEV revision `dbab968bc8585b8cf6a42dfb6933fabbd8b1f797`, promoted to main `c946e3f15310a7d1890a2e8d719293e4ef9d8659`, CBPF S117 `ff4778db8c7898c5bb766b2ff242d473e50cf3be`, ABI 4. Permanent [47893073998](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47893073998) passed on both platforms. Independently downloaded Linux artifact 16091939004, checked ZIP SHA-256/CRC, guest manifest and lock. Guest is 30,503,359 bytes, SHA-256 `a694f9761feb34eb4ff33b3d8ea3e6b6f28b4eef450ce6e9b3763304b35a9151`. Its unified build/check action took 59.209 s including a 52.39 s integration test, on the upstream extended run with existing build outputs. This is not a new consumer cold-build or per-model execution measurement.

Historical independent consumer evidence ([Change 0064](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/blob/158663d2463f5bc8f5b597e17be2974516d465dc/docs/changes/0064-consumer-contract.md), run 47369474681) measured a different three-command callback model: 721.272 ms Linux, 484.920 ms Windows. Earlier [Change 0057](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/blob/main/docs/changes/0057-cargo-consumer-footprint.md) measured standalone optimized consumer executables of 20,296,048 and 14,071,296 bytes plus a separate guest. Neither is comparable to the current Remote debug binary or arithmetic-only reference. No direct speed ratio, distribution size or new embedded-interpreter cost is inferred.

I011 must prove the exact candidate pair in an opt-in consumer build with a stub callback before attaching it to SolidCraft. The normal application build stays free of heavy interpreter/engine features until a separate measured decision. Do not copy the existing runtime, guest builder or old Remote controller. Keep the Cargo lock review and guest provenance explicit. Only the CAD connection worker owns its socket; the model execution service owns Runtime and uses bounded requests to the CAD owner when real CAD is enabled. No GUI-thread execution, shared socket or automatic fallback.

## Out of scope

CBPF model generation in SolidCraft (I011), editor integration, file permissions, sandbox implementation, Assistant, production distribution.
