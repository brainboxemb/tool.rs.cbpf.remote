# I043 — Mandatory sandboxed execution and document interface (#135)

## Goal

Allow an agent to develop a CBPF CAD document through repeated edit, validation, Run and inspection without individual approval for each routine operation. Require isolation for agent work, regardless of whether a human approves generated source. Preserve the one-executable product and independent Remote architecture.

## Decision and current limitations

The maintainer approved mandatory sandboxed agent execution and the document interface on 2026-12-10. The eventual common model execution path is WASM for both human and agent. Embedded Wasmtime is permitted; I013's rejection of the old Forge Runtime dependency remains in force. Existing I038 evidence used fixed benign source after review and disconnect; it does not demonstrate sandboxing or arbitrary agent execution. Existing native execution and external ACP process permissions are not a sandbox. No autonomous execution is enabled by this change.

## Proposed document interface

Names below describe logical operations, not a frozen wire protocol. Use ordinary Rust modules and existing source/revision, command and history owners. Do not duplicate model state or CAD semantics.

| Operation | Input | Result / failure |
| --- | --- | --- |
| Open working session | Explicit user grant for one document, bounded lifetime/resources | Opaque session identity, authorized source snapshot and revision; deny invalid scope. |
| Read source / API | Session, document, revision | Authorized text and matching API reference; deny stale/revoked access. |
| Edit working source | Session, expected revision, bounded replacement | New working revision; reject stale edit without mutation. |
| Validate | Session, exact working revision | Bounded diagnostics; no CAD capability or publication. |
| Run | Session, exact working revision | Run identity and isolated result or bounded failure; never native fallback for agent source. |
| Inspect | Session, exact Run identity | Recorded measurements, parameters and diagnostics; no arbitrary backend command. |
| Cancel / revoke | Owner or session cancellation | Stop new work, interrupt guest, discard late results and clean up owned staging resources. |
| Publish | Explicit local user action, exact working revision and verified result | Owner-controlled source/CAD commit; refuse stale or unverified state. |

A session grant authorizes routine operations once. It does not authorize file writes, existing CAD document changes, arbitrary filesystem/network/process access or publication. User-visible limits and revocation are required; enforce them at the host, not in agent instructions. Do not issue a long-lived unrestricted token to the guest. Preserve provenance through edits, saves and reloads; unknown provenance must not silently become trusted during migration. Until the sandbox is qualified, block native execution of agent-originated or unknown-provenance source unless a separate independently established trusted-local provenance policy applies; manual acceptance alone is insufficient.

## Execution and trust boundaries

- Fresh bounded WASM instances evaluate actual RustPython and CBPF. No ambient WASI filesystem, sockets, process spawning or inherited secrets. Project imports, if supported, use explicitly granted immutable source bytes. Limit memory, execution time, fuel and output; bound host calls and cancellation separately.
- The trusted document owner controls exact document/revision/Run identity and publication. The guest has no SolidCraft token or direct network. A host-owned CAD capability binds each request to an isolated working document. Use actual CBPF modeling commands without a second modeling API or expression engine. Establish backend enforcement for document-local effects; a guest-provided document ID or command allowlist alone is not proof of isolation. Deny unsupported global/external effects and fail closed if isolation cannot be guaranteed.
- The external ACP process is another trust boundary. It must not receive ambient host authority or unrestricted terminal/filesystem/network/CAD tools in autonomous mode. Provider communication must be separately authorized and constrained. Evaluate OS containment or a constrained provider adapter independently; WASM for model code does not contain an arbitrary native agent process.
- Explicit user publication is distinct from generating a working CAD result. A failed or cancelled run cannot publish. Do not claim rollback when a timed-out backend call may have taken effect; quarantine uncertain working state and verify cleanup.

## Verification specification

| ID | Test | Expected result |
| --- | --- | --- |
| V01 | Session with allowed source, repeated edits, stale revision, wrong document and revoke | Authorized operations succeed; denied operations leave source and existing CAD untouched. |
| V02 | Agent-generated source after local acceptance; missing guest or provenance | No native fallback; explicit denial if isolated execution is unavailable. |
| V03 | Guest attempts host file read/write, network, process launch, secret access | No ambient capability; no side effects on Linux or Windows. |
| V04 | Infinite computation, memory/output exhaustion, cancellation and stalled host call | Bounded termination, responsive owner, no late publication; next valid Run succeeds. |
| V05 | CAD request targets another document, global action or external I/O; backend timeout | Independent denial or fail-closed quarantine; original inventory and revisions unchanged; cleanup verified. |
| V06 | Representative actual CBPF parameters, sketches, components and multi-body models | Real SolidCraft geometry and parameter observations agree with independent expected values; both platforms. |
| V07 | Contained agent tries unrestricted tools, accesses another source or bypasses session | Denied independently of prompt behavior; provider communication remains within approved scope. |
| V08 | Deterministic peer performs multiple edit/validate/run/inspect cycles under one grant | No repeated approval for routine work; exact revision/result binding, no implicit publication, explicit local publication succeeds. |
| V09 | Exact portable application and dependency identities | One executable on both platforms, existing workbench acceptance retained, build/test and startup times recorded separately. |

First qualify pure document/session state and provenance, then independent WASM execution, then actual CAD capability, then contained agent integration. Compare existing native fixtures before retirement. Existing historical qualification remains valid for its original scope. No new dependency or executable behavior is introduced by this design change.

## Status

Approved direction; implementation details and verification are pending. The initial PR is documentation-only. I042 remains independent maintenance.
