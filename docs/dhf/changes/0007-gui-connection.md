# I007 — Connect to SolidCraft from the GUI (#18)

## 1. Purpose

Allow the GUI to connect to a running SolidCraft desktop while remaining responsive.

## 2. Change and requirements

The window owns configuration and presentation. A connection thread owns the socket, token and protocol requests. The GUI submits a command through a bounded channel and polls the result without blocking.

| State | Available action |
| --- | --- |
| Disconnected / Failed | Edit settings and connect. |
| Connecting / Checking / Disconnecting | Show progress; refuse another command. |
| Connected | Check or disconnect. |

The historical configuration is a nonzero loopback port and a regular token file (maximum 256 bytes). Authenticate and verify revision and document inventory before reporting Connected. Connected describes the last successful check, not continuous liveness.

Use increasing request IDs and ignore stale events. Keep the two-second network deadlines. Stop between requests and join the thread outside the GUI event loop. Do not retry or reconnect automatically. Retain the CLI through the same connection service.

## 3. Acceptance criteria

- Mock tests prove nonblocking submission, one outstanding request, socket reuse, stale-event handling, safe failures and shutdown.
- Actual GUI smoke opens a window and observes asynchronous failure with invalid configuration.
- Real desktop checks on Linux and Windows preserve the original 210 mm³ body and revision; wrong tokens and closed ports fail.
- The existing first-box and CLI checks pass.

## 4. Status and verification history

Historical connection design. Automatic discovery was added in I022a. See [I007-01](../reports/I007-01.md) and [I007-02](../reports/I007-02.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0007-gui-connection.md).
