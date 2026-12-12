# I022a — Discover the running SolidCraft session (#68)

## 1. Purpose

Let the user connect to SolidCraft without manually entering a port or token file.

## 2. Change and requirements

Use the documented SolidCraft control directory. Read current.port (at most 64 bytes, containing a valid nonzero port) and resolve the corresponding token file.

Honor SOLIDCRAFT_CONTROL_DIR when supplied. Otherwise use LOCALAPPDATA/SolidCraft/control on Windows and the documented XDG or home data directory on Linux.

Do not scan ports or expose the token in the UI or logs. The existing connection service owns authentication. Each explicit Connect refreshes discovery. If no session is available, explain how to enable the SolidCraft control channel. Manual configuration remains an advanced option.

Keep existing CLI and verification contracts. This change does not select an interpreter or distribution architecture.

## 3. Acceptance criteria

- Unit tests cover valid, missing, malformed and oversized discovery files and platform directory selection.
- Real CAD checks prove discovered connection and unchanged original geometry/revision.
- The Windows fixture uses standard LOCALAPPDATA; the Linux fixture retains its isolated override.
- Existing manual-configuration failure, GUI and real model regression checks pass.

## 4. Status and verification history

Automatic discovery was integrated separately from the withdrawn CPython package. See [I022a-01](../reports/I022a-01.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0022a-discovery.md).
