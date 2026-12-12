# I087 — Apply explicit empty folder scope to model callbacks (#239)

## Goal

Use the already verified control request scope on model-owned CAD callbacks. Preserve the current application Run and Apply workflow without granting any new operation or source execution authority.

## Change

The existing host lifecycle retains ownership of document creation, inspection, activation and parameter readback. The model callback forwards its unchanged arguments to the explicit host-owned unsaved document through execute_scoped_request with empty allow_paths and design_folders and allow_open_design false. Share existing request budget and uncertain-write formatting; never retry a write. Reject the six transport authority fields before stage creation and at scoped dispatch.

Review SolidCraft v0.61.0 crates/engine/src/plugin.rs FILE_COMMANDS. The current model-family rules already exclude most of those commands, but assembly.propagate, component.links, inspect.where_used and the full sketch.insert_* family need explicit rejection. Retain all other current restrictions, including document-local configuration/material restrictions until separately reviewed. This is a conservative narrowing of the earlier #187 candidate, not an exhaustive effect policy or sandbox. The existing recovery-directory behavior remains a backend limitation.

## Acceptance

- TCP stub verifies exact target, empty folder scope, original arguments/reply and unchanged host lifecycle envelope.
- Reject all six authority fields and all listed SolidCraft external commands before dispatch. Invalid command or expired/cancelled request sends no traffic. Lost scoped write remains uncertain with no retry.
- Existing actual standard GUI and Run/Apply checks pass on Linux and Windows. No source admission change; isolated product and agent launch remain unavailable.
