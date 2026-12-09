# I022a — Automatic SolidCraft discovery (#68)

## Goal
Default Connect discovers the running SolidCraft session, no user port or token entry. Separate this behavior from the withdrawn CPython package #65. Existing worker still owns authentication and commands; no dependency or execution-engine changes.

## Design
Read SolidCraft 0.57.0 documented current.port (max 64 bytes, valid nonzero u16) and per-port token file path in SOLIDCRAFT_CONTROL_DIR or documented platform data directory. Windows LOCALAPPDATA/SolidCraft/control; Linux XDG_DATA_HOME/solidcraft/control or HOME/.local/share/solidcraft/control. Never scan ports, never read/log token in UI. Explicit Connect refreshes lookup; report absence with instruction to enable SolidCraft Preferences > Assistant > Agents through MCP. Manual fields advanced only. Place discovery under connection module. Existing explicit CLI and verification contracts retained.

## Acceptance
Unit tests for valid, missing, malformed, too long and environment location. Existing real CAD fixture proves discovered connection through the worker via a read-only CLI diagnostic and compares original revision and geometry. Windows host fixture uses isolated standard LOCALAPPDATA, no special control-dir override. Linux retains existing override fixture. GUI smoke still verifies explicit manual connection failure, existing model regression remains unchanged. This is not a new distribution or selection of CPython. No user preview until I023 engine and packaging are ready.
