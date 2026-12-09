# CBPF Remote — First Windows test

This is a development test package, not a production release. It supports a simple centered CBPF Box. More advanced CAD operations and project imports are not yet enabled.

## Start

1. Extract the entire ZIP into a folder. Keep the executable and runtime directory together.
2. Use SolidCraft 0.57.0. Start its desktop with the control endpoint, for example from PowerShell: `& "C:\path\to\solidcraft.exe" --control 8765`. Use the actual installed executable path. The endpoint must be on the local machine.
3. Launch `cbpf-remote.exe`. Enter port 8765 (or your chosen port) and the SolidCraft-generated token-file path. Do not copy the token value into source. The token location depends on the SolidCraft control-directory configuration; if needed, set SOLIDCRAFT_CONTROL_DIR before starting SolidCraft to an existing private directory, and select its `8765.token` file.
4. Connect. The editor starts with built-in example text. To open the packaged model.py file, enter its path and select Open. Select Run. The first run prepares the Runtime; the window remains responsive. A new unsaved centered box should appear in SolidCraft.
5. Change 20 to 25 and Run again. Expected volumes: 24000 and 30000 mm³. Each run uses a separate new document. Existing documents must not change.
6. Enter a source-file path and select Save if desired. This saves only Python source, not a CAD document.

Unsupported operations or invalid source produce an error. On a failed write a partial new tab can remain; no automatic retry or rollback is performed. The current model must use one numeric centered Box. No automatic guest download, arbitrary host command execution or complete sandbox guarantee.

## Feedback

Report whether connection, first Run, edited Run and source saving work; include the displayed error if one occurs, but never send the authentication token. The matching guest and exact source revisions are recorded in provenance.json and SHA256SUMS.txt.
