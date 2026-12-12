# I042 — Preserve selected Run result on serialized request overflow (#133)

## Goal
Meet I039's existing replacement requirement for both message bounds. A candidate result whose composed text fits 16 KiB can still exceed the 32 KiB serialized request bound. Send already refuses it; attachment currently replaces the prior result before discovering this bound.

## Change
Use the existing ready-session frame-size calculation when adding or replacing a result. Validate the composed text and exact serialized request before committing the selection. On either failure, restore the previous result. Keep the existing Send preflight and transport validation, no truncation or new protocol. A missing ready-session size is also a refusal.

## Verification
- Construct a retained synthetic diagnostic of repeated backslashes and a permitted long session ID. Find the exact inclusive 32 KiB request boundary while composed text remains at or below 16 KiB. Accept the boundary and reject an over-limit candidate. Use the existing JSON-RPC request shape and exact serialization, not estimated expansion.
- With a previously selected small result, attempt the over-limit replacement. Confirm the old selection and exact composed preview remain unchanged.
- Verify missing frame-size observation is refused and preserves prior result. Existing text-limit, stale-source, remove and ordinary chat tests remain.
- Existing GUI and transport behavior must remain. No automatic sharing or new permission.

## Current reconciliation

The current Chat and Draft still replace the retained selection after checking only composed text. Reuse the earlier test and exact frame-size check from #134, retaining the current monotonic source revision and stale-source tests. The Assistant launch and execution restrictions remain unchanged; this is a retained-context maintenance change, not a new capability.
