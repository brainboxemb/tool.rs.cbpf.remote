# I066 — Shared workbench commands (#195)

## Goal

Restore the Remote command interface used for practical tests and the local incoming MCP adapter. Use the same application operations for GUI, automation and tests, following the original Remote's `src/commands.rs` and SolidCraft's shared command dispatcher. Do not send MCP messages internally.

## First slice

Give the existing Connect, Check, Disconnect, Run and Apply operations stable command names. Route their GUI and existing executable smoke actions through one owner-side dispatch function. Return the actual submitted action ID, not a claim that CAD execution completed. The existing worker and completion events retain ownership of execution. A rejected or busy operation must not report an accepted action ID. Preserve source, project and parameter guards and existing error reporting. Read connection status through the same command interface without reporting private endpoint data.

This is an internal command boundary, not the incoming MCP listener. Keep it independent of the Assistant grant and do not expose it externally until explicit trusted test-session authorization, file scope and safe execution admission are verified. Reuse the former authenticated local HTTP MCP adapter and its SDK after reviewing dependencies and the lockfile. Do not implement an ad hoc HTTP parser or introduce a second CAD execution path. Project imports and parameter revision failure remain separate P0 fixes.

## Verification

- Stable unique IDs and strict empty argument validation for this initial command subset.
- Read status without mutation; refused disconnected Run and Apply do not submit an action.
- Existing GUI smoke uses the same dispatcher and real worker; verify Connect, Run, repeated Apply and Disconnect through actual SolidCraft, independently check geometry and earlier documents.
- Linux and Windows qualification; preserve existing source/parameter checks and single executable.

## Status

First slice only. No MCP listener or external execution permission yet. No qualification claim before observed results.
