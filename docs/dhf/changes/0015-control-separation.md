# I015 — Separate SolidCraft transport from the fixed CAD verification fixture (#39)

## Goal

Remove geometry, fixed Box commands, verification metrics and CLI presentation from the SolidCraft communication component. The component must be independently buildable and testable without GUI, model execution or CBPF.

## Ownership

- crates/control: TCP connection, authentication, request/reply framing, request IDs, deadline, bounded reply size, redaction, request outcome (not sent/refused/possibly sent). No model, geometry, document ownership, command interpretation, performance measurement or presentation. A generic command API accepts name, JSON parameters and optional target; revision and document list convenience calls retain their wire semantics. No retries.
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
- Standalone control package cold/warm/source-edit build and tests measured; no GUI/execution dependency. Source-only transport change must select transport and affected app tests, not unrelated execution checks. Actual separate package run proves the graph. Use standard Cargo, no temporary bootstrap workflow in final integration.

No production Box modeling API, new CAD capability or editor changes. I014 (#37) source-only model experiment remains independent.
