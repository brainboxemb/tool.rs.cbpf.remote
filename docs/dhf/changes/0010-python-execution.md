# I010 — Investigate Python execution (#24)

## Goal

Establish the cost and interface of executing one small deterministic Python model script from Rust, without a SolidCraft desktop or GUI involvement. Decide how to reuse the existing Forge Runtime before integrating CBPF in I011.

## Existing foundations

| Approach | What exists | Constraint |
| --- | --- | --- |
| Installed CPython | Host Python 3.12 is already used by the build environment | Baseline only, trusted script, external process; not a sandbox or bundled interpreter |
| Forge Runtime native interpreter | Existing library with opt-in RustPython interpreter | Trusted-only; compile and binary cost must be measured before adding it |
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

## Out of scope

CBPF model generation in SolidCraft (I011), editor integration, file permissions, sandbox implementation, Assistant, production distribution.
