# I003 — Direct SolidCraft connection

Issue #5. Approved 2026-12-08. Replaces the earlier MCP bridge proposal.

## Purpose

Connect to an already running SolidCraft desktop without starting a CLI process or another CAD engine.

## Design

Use the [SolidCraft 0.57.0 control protocol](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/docs/control-protocol.md). Connect to 127.0.0.1 only. Send one JSON line per request and read one reply line; check the request ID and success flag. Read the token from the explicit token file. Automatic discovery and environment-based token selection are deferred. Authenticate on the first request. Reuse the socket for successive reads. Never print the token. Use a two-second connect and per-request deadline for these short read-only calls, a 1 MiB reply limit, and close the connection on any failed exchange. No automatic retry.

The first check is a command-line entry point: --solidcraft-check PORT TOKEN_FILE. It reads document.revision, calls engine.execute with document.list, then reads document.revision again. It reports timings and checks that the original document identity and revision did not change. No CAD edits, UI connection button, CLI bridge, runtime, Python interpreter or WASM. The control protocol document describes active-document semantics; explicit document targeting must be separately verified before enabling edits.

## Acceptance

- Independent local socket tests: authentication on first request, reuse, correct IDs, refusal, malformed/oversize reply, disconnect and timeout. No secret in diagnostic messages.
- Use the actual pinned 0.57.0 desktop, with an isolated control port and token. Run the application against it and check the returned tab inventory and unchanged revision. Confirm refusal after desktop shutdown.
- Keep existing I002 checks. Measure connect and individual request wall time, Rust build/test time and actual desktop setup separately. No claimed MCP speedup without comparable measurements.
- Retain the exact source, desktop package hash and test results. Complete DEV acceptance and post-merge report before calling I003 complete.

The control task uses the pinned official desktop package on hosted runners, separate from ordinary Cargo tests. The work branch can omit control during focused development. Independent Python socket queries compare the Rust client's result and original document revision, and test wrong-token and closed-port rejection. First implement and test the wire protocol. If actual desktop verification is still pending, retain the work branch and report that limit.
