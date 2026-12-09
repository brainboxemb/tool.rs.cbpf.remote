# I015 — Separate SolidCraft transport from the fixed CAD verification fixture (#39)

## Goal

Remove geometry, fixed Box commands, verification metrics and CLI presentation from the SolidCraft communication component. The component must be independently buildable and testable without GUI, model execution or CBPF.

## Ownership

- crates/control: TCP connection, authentication, request/reply framing, request IDs, deadline, bounded reply size, redaction, request outcome (not sent/refused/possibly sent). No model, geometry, document ownership, command interpretation, performance measurement or presentation. A generic command API accepts name, JSON parameters and optional target; revision and document list are invoked by the application using the generic API. No retries.
- Application connection worker: sole owner of the socket and lifecycle; continues to reject competing requests and stop on failure.
- src/verification/box_fixture.rs: the existing temporary test-box sequence, document and geometry assertions, fixture-only timing. Keep existing test-box GUI/CLI behavior pending a replacement by real model execution. Do not copy the full legacy communication file into a library.
- CLI boundary: serialize the fixture report as existing JSON. GUI derives display dimensions and volume from one validated measurement; do not store duplicate geometry fields. Keep verification timing grouped in the fixture, never in the transport.

## Implementation stages

First separate protocol and fixture in ordinary modules so the behavior change is reviewable; retain the exact existing verification and safety tests. Then move the protocol-only module into crates/control as a local library, using one Cargo-generated lock and a separate package-specific test. Only serde_json is required; no new external package identity. Keep the existing app as default workspace member. Model execution remains an independent crate, not an app dependency. No design change to interpreter or sandbox.

## Acceptance

- The transport module has no BoxResult, fixed geometry, fixture timings, CLI result formatting or UI imports. No CAD-specific test fixture in its production code; protocol tests exercise generic named commands.
- Verify authentication, ID mismatch, malformed/oversize reply, disconnect, deadline, no retry and redaction. Preserve every original fixed-box test outside transport, including invalid document ID, uncertain write, refusal, cancellation, geometry failure and original-document preservation. No loosened checks or retries.
- Fixture report owns a single validated measurement; dimensions/volume accessors derive values. CLI output and GUI display unchanged, timing fields remain compatible for independent verifier. Exact unit tests for the conversion.
- Direct-control tests pass on Linux and Windows; real independent SolidCraft fixture measures 20×30×40 box, closed body and 24000 mm³, original document preserved. Existing CLI and GUI checks pass.
- Standalone control package cold/warm/source-edit build and tests measured; no GUI/execution dependency. Production transport source selects transport and affected app tests, not unrelated execution checks; transport test-only edits select transport independently. Actual separate package run proves the graph. Use standard Cargo, no temporary bootstrap workflow in final integration.

No production Box modeling API, new CAD capability or editor changes. I014 (#37) source-only model experiment remains independent.

## Intermediate qualification

- Stage 1 [48313708431](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48313708431) passed Linux and Windows with the fixed Box sequence separated from transport, existing real desktop checks retained.
- Stage 2 [48314339320](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48314339320): standalone Linux graph exactly six packages (local control + serde_json/serde_core/itoa/memchr/zmij). 10 transport tests passed; cold isolated build 1.52 s, test 0.54 s, warm unchanged 0.04 s, source-edit/restored 0.14/0.14 s; rlib 1,162,486 bytes. Rust/Cargo 1.99.1; initially empty target (dependency graph inspection/download precedes build). Generated lock SHA-256 700812b6411356c4bf23ad0d356ddcf56867e5a13cdd820986dc2b24bade14fd; only one local package and the app dependency edge added. Restore normal workflow and this lock before full qualification.
- Final task selection uses one common library graph/test helper for transport and execution, no separate workflow or build framework. The ordinary app stays the default Cargo workspace member. Both CLI adapters now live in src/cli.rs; fixture and transport tests are separate source modules. No production transport code recognizes fixed CAD commands or geometry.

## Cross-platform regression correction

Final integration run 48314749780: Linux passed all tasks; Windows passed transport (10 tests), application, GUI and real CAD, but failed the existing exact 4096-byte execution boundary test. Python text stdout translates LF to CRLF on Windows; the protocol's JSON output was 4097 bytes rather than 4096. Emit the JSON result explicitly as UTF-8 bytes with a single LF, preserving the existing byte limit and exact boundary test. No test threshold relaxation. Requalify both platforms. This fixes an I013c defect exposed by I015, not a transport failure.

## Performance priorities

Owner clarification: cold builds are rare and are reference measurements, not the optimization target. Prioritize changed-library builds, actual dependency reuse, ordinary CI feedback and end-to-end feature progress. Do not start a prolonged infrastructure redesign before proving actual CBPF model loading and CAD execution. Refactor directories at real ownership boundaries as functionality grows.
