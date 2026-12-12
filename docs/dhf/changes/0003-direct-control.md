# I003 — Direct SolidCraft connection (#5)

## 1. Purpose

Connect to a running SolidCraft desktop without launching another CAD engine or using an MCP bridge.

## 2. Change and requirements

Use the SolidCraft 0.57.0 control protocol over loopback TCP. Each newline-terminated JSON request has an ID. Check the ID and success flag in its reply. Authenticate the first request with the token from an explicit file and reuse the authenticated socket.

Use a two-second connect/request deadline and a 1 MiB reply limit. Never log the token. Close the connection on a failed exchange; do not retry automatically.

The historical CLI command `--solidcraft-check PORT TOKEN_FILE` reads the revision, lists documents and reads the revision again. It does not modify CAD geometry. Automatic discovery is a later change.

## 3. Acceptance criteria

- Mock TCP tests cover authentication, socket reuse, IDs, refusal, malformed/oversize replies, disconnect and timeout.
- The actual desktop check returns the correct document inventory and leaves the original revision unchanged. Wrong tokens and a closed port are refused.
- Retain desktop package identity, independent observations and timings on Linux and Windows.

## 4. Status and verification history

The direct connection direction was approved on 8 December 2026. PR #10 and its DEV run passed. See [I003-01](../reports/I003-01.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0003-direct-control.md).
