# I069 — Local Remote MCP adapter (#195)

## Goal

Restore the former Remote's own authenticated local MCP server so that an independent client can inspect the actual workbench and invoke the same connection actions as the GUI.

## Scope

Reuse the former Remote `src/incoming_mcp.rs`, `src/mcp_http_policy.rs` and pinned rmcp/HTTP SDK dependencies from 6a236ac32bbc6cfce22b17c67fce7bf1191732b3. Adapt only its owner dispatch to I066 shared commands. Do not copy the former Runtime or implement an HTTP parser. One application executable, explicit local enable/disable, exact IPv4 loopback, fresh OS-generated bearer, bounded HTTP and queue deadlines, no token in diagnostics or persisted settings. No network thread access to the editor, filesystem or CAD connection.

Initial trusted local test grant exposes connection status and Connect/Check/Disconnect (using the local selected endpoint only), retained communication metadata, current source-bound confirmed parameter observation and run result. It cannot change source, open arbitrary paths, run or apply CAD models, save files, or grant an Assistant session. Expand the ordinary workflow only after I045b shared WASM execution admission and explicit test scope are verified. No native fallback.

The original SDK dependencies are absent from the current lock. Resolve them with ordinary Cargo on a real build environment and retain a reviewed exact lock; do not manufacture a lockfile or add a permanent resolver workaround. This candidate depends on I066 #196; reconcile after I066 integration.

## Verification

- Former HTTP admission and lifecycle tests, exact tool catalogue and strict arguments, stale/dropped/revoked/expired owner requests, bounded queue, no credential in results.
- Real MCP client initialize/list/call and unauthorized denial against actual workbench; compare the connection action ID and observed state with the same GUI owner.
- Confirm local disable revokes old handles; no unintended CAD execution or source access.
- Linux first development, Windows executable acceptance; no release before both.

## Status

Candidate work in progress. No qualification until exact dependency lock and actual MCP client tests pass.
