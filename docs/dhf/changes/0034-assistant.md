# I034 — Restore the optional Assistant workflow (#117)

## Purpose
Restore the previous Remote Assistant as a user-selected optional connection, not a second runtime or model owner. Reference the pinned previous Remote 6a236ac32bbc6cfce22b17c67fce7bf1191732b3: change 0072 (ACP state), 0106 (actual preview), 0147 (native viewport), 0198 (fixture readiness), src/assistant.rs, src/assistant/wire.rs, src/assistant/connection.rs, src/assistant/discovery.rs and process_transport.

## Scope and boundaries
I034 first slice: actual local installed-agent setup, connect, streamed conversation, cancel, disconnect and cleanup in the existing eframe workbench. Start only after explicit user action and configured adapter selection. Use the existing qualified ACP wire/session behavior and strict bounded process transport where portable. No automatic agent install, provider login, source sharing, filesystem/terminal grants, MCP server or CAD action. Reject unsolicited permissions and unsupported methods. External agents have their own OS permissions; ACP is not a security sandbox.

The next slice will restore explicit revision-bound model context and use I033's single exact API catalog. Any source authoring must use a separate reviewed proposal/update workflow; no automatic CAD execution. Preserve single executable, existing editor source and CAD ownership.

## Reuse and dependency review
The old incoming-mcp feature includes legacy forge-wasm-host/project-preprocessor, rmcp/axum, tokio/hyper/tower, getrandom and subc-jobobject. Do not copy this graph for chat. The portable state/wire code uses serde_json and standard Rust. Existing Cargo.lock already has nix 0.31.4/0.32.0, libc and windows-sys 0.61.2. Review exact platform process-group/Job Object requirements and existing locked APIs before introducing direct dependencies/features. Review original code and license notices before reuse. Existing model-execution supervisor is designed for trusted direct children; it must not be presented as complete external-agent process-tree ownership. No new framework.

## Acceptance
Record the exact adapter command, bounded framing, correlated handshake/session/prompt responses, timeouts, streaming text, cancellation/draining, failure and process-tree cleanup before implementation. Qualify actual deterministic local ACP peer and native workbench UI on Linux and Windows; no provider credentials in CI. Verify no source/CAD mutation, no unsolicited sharing or permission, no raw secret-bearing payload logs, no stale-turn updates and no orphan processes. Manual acceptance with maintainer's own configured agent is separate. Update architecture and user guide and executable-specific test report.

## Status
Design preparation. I033 PR qualified and merged; its permanent DEV gate is independent. Exact transport and UI implementation not yet selected. Review the old portable code before editing.
