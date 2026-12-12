# I075 — Verify Remote's local MCP against an actual SolidCraft desktop (#195)

## 1. Purpose

The initial I069 HTTP test exercises the actual workbench owner but deliberately fails the connection. Demonstrate that the ordinary executable's local MCP listener works with the actual GUI and desktop, using the same connection actions as the user.

## 2. Change and requirements

Reuse I069's explicit Local MCP enable/disable, authenticated listener, owner queue and shared command dispatcher. Extend the existing executable smoke mode family with a fixed connection-only fixture. A separate bounded HTTP client uses the public MCP initialize/list/call protocol. It runs on its own thread; it may not access the GUI or CAD connection directly. Reuse the existing HTTP test client helper; no SDK or runtime dependency change. The grant remains connection actions and retained observations only. The fixture obtains its fresh credential in memory from the ordinary local grant; do not write credentials to logs, reports, command line or files. No listener is started in the normal product unless the user enables it.

The fixture uses the existing automatic SolidCraft discovery path. Verify Connect, Check, Disconnect and reconnect, with real submitted action IDs, idle completion, actual command names and action labels. Refuse missing authentication, ungranted model Run and invalid arguments without dispatch. Shut down the local listener through the same owner lifecycle. Compare the observed desktop identity/revision with the independent verifier. Do not execute arbitrary source or add a new CAD command.

## 3. Acceptance criteria

- Actual ordinary executable window, real HTTP MCP client, actual checksum-pinned SolidCraft desktop on Linux and Windows.
- Initial state disconnected. Each accepted action returns its actual submission ID; poll until completion rather than treating submission as success. Connect and Check produce successful revision/list/revision exchanges with the matching action ID; Disconnect closes the connection and reconnect works.
- No credential in emitted evidence. Missing authorization is refused; invalid/ungranted requests leave no additional action. The disabled listener no longer accepts requests. Preserve all existing CAD documents, independent revision and geometry; no source changes.
- Keep existing I069 unit and TCP tests, verify the same tested executable hash, and record a separate executable report case. This is connection and metadata acceptance, not MCP Run/Apply acceptance.

## 4. Status

Implementation depends on I069. Do not introduce a second application command path or extend execution admission.
