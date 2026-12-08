# I007 — SolidCraft connection from GUI (#18)

## Goal

Configure and connect Remote to a running SolidCraft desktop from the GUI without blocking rendering or coupling the window to the TCP protocol. Prove that the connection service works without a window.

## Architecture

```text
Application
  | starts / stops worker
  |
  +-- GUI thread                         Connection worker thread
      port, token-file path              owns socket and token loading
      Connect / Check / Disconnect
      try_send(Command + ID) ----------> serialized protocol requests
      try_recv(Event + ID)  <---------- typed result and state
      render last result                 solidcraft.rs -> SolidCraft
```

| File | Responsibility |
| --- | --- |
| src/main.rs | Entry point, CLI dispatch; start GUI |
| src/gui.rs | Editable configuration, buttons, presentation, nonblocking polling |
| src/connection.rs | Client handle, command/event contract, worker lifecycle, read-only snapshot |
| src/solidcraft.rs | Existing TCP protocol, authentication, SolidCraft commands |

Use one standard Rust worker thread, a bounded command channel and an event channel. At most one user command is outstanding. The application owns the worker's join handle; the window receives only its client handle. The worker does not import egui. No async runtime, shared socket mutex, thread per click or new dependency.

## Input and command contract

Configuration: nonzero loopback TCP port (u16), path to an existing regular token file. The GUI parses the port; the worker reads at most 256 bytes from the token file and uses the existing token validation. The token is not displayed, returned in events or logged. No automatic port discovery or persisted configuration in I007.

| Command | Allowed state | Worker action | Success state |
| --- | --- | --- | --- |
| Connect(config) | Disconnected, Failed | Load token, connect TCP, authenticate with document.revision, read document list and final revision | Connected |
| Check | Connected | Read revision, document list and final revision on the same socket | Connected |
| Disconnect | Connected, Failed | Drop socket if present | Disconnected |

A connected TCP socket is not sufficient: the authenticated read replies must be valid. A snapshot contains the document ID, revision, document count and whether the before/after revision matches, with the original protocol results retained for the existing CLI output. A concurrent edit can change the revision; the GUI reports that snapshot as changed rather than presenting it as atomic. No heartbeat: Connected means the last check succeeded, not a continuous liveness guarantee.

## State and threading

| State | GUI action |
| --- | --- |
| Disconnected | Edit configuration; Connect |
| Connecting | Show progress; no second command |
| Connected | Show last result; Check or Disconnect |
| Checking | Keep window responsive; no second command |
| Disconnecting | Show progress |
| Failed | Show safe error; edit configuration, Connect or Disconnect |

The client assigns an increasing request ID and uses try_send. An outstanding command prevents additional submissions; unexpected full or disconnected channels return an error immediately. The GUI calls try_recv during frames and applies only the pending request ID. Request repaint after 30 ms while a command is pending; idle UI has no polling loop. The service client also supports a blocking bounded wait for CLI and tests, never called in a frame.

The worker processes commands serially. A failed connect or check drops the socket and returns Failed. Do not retry or reconnect automatically. Disconnect is local socket disposal, not a CAD command. All network exchanges retain the I003 two-second deadlines. On shutdown set a stop flag and wake the worker; check it between exchanges. Join only after the GUI event loop has returned. An in-progress OS filesystem operation is not guaranteed cancellable; use a regular local token file. No model writes or hard cancellation of future modeling commands in this step.

## CLI and verification reuse

Keep --solidcraft-box unchanged. Route the existing --solidcraft-check PORT TOKEN_FILE through the same worker's Connect and Disconnect commands. Preserve its JSON fields and stable-revision requirement; the command waits outside a GUI. This allows the existing real-desktop fixture to exercise the worker without adding a second desktop or a new fixture command.

## Acceptance

| Check | Method | Expected |
| --- | --- | --- |
| Authentication and snapshot | Mock TCP server; existing real desktop fixture | Valid revision and document list; Connected only after valid replies |
| Nonblocking client | Mock server holds first reply until test releases it | Submission and poll return while reply pending; second command refused |
| Persistent connection | Mock server checks request sequence | Check uses same authenticated socket; Disconnect closes it; reconnect uses new socket |
| Failure | Mock refusal, invalid config, remote closure | Safe Failed event; no retry; reconnect explicit |
| Stale event | Client unit test | Mismatched request ID ignored |
| Shutdown | Mock server holds reply, request stop, release | No next protocol exchange; worker joined outside GUI |
| GUI smoke | Actual window, invalid token-file configuration | Window renders, receives asynchronous failure, disconnects, closes |
| Real SolidCraft | Existing Linux and Windows control fixture | Seed a 210 mm³ body before worker connection; independently compare its geometry and revision before and after the worker check; wrong token and closed port refused |
| Regression | Existing Rust and desktop tests | First box creation still passes |

Record timing as evidence, not an arbitrary pass threshold. After two Linux fixture timeouts following the successful worker check, the independent verifier uses a separate 10 s reply deadline (2 s connect), records reference durations and retains redacted desktop failure logs. Product deadlines and all geometry acceptance values are unchanged. Unknown-target refusal requires a valid matching error response. No new dependencies. I008 owns CAD writes and diagnostic follow-up #15.

## Out of scope

Python, CBPF integration, model editing, automatic discovery/reconnect, heartbeat, saved configuration, general CAD command queue, concurrent model editing and automatic rollback.
