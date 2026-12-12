# I031 — Parameter workbench

## Purpose

Restore the established parameter workbench after generic CBPF execution. Present actual SolidCraft parameters for the exact generated document and source.

## First slice: observation and pending edits

After successful model publication, the connection worker reads document.revision, parameters.list filter all, and document.revision, explicitly targeting the generated document. Accept only the same document ID and stable revision. Keep a typed snapshot independent of the GUI. A failed parameter observation is reported separately from the already completed model; do not pretend its geometry failed. If the transport fails, invalidate the connection before further operations.

Show the previous workbench's Name, Expression, Value, Unit, Comment, Used by and Named/Dimensions/Key filters. Display actual native values; do not infer them from source or geometry. Keep pending numeric edits distinct from confirmed expressions and values. Only independent literal finite numeric user parameters with matching display unit, no dependencies, no error and no read-only flag can be edited. Derived, driven and text rows remain read-only. Pending changes are local and explicitly revertible. This slice does not expose a mutating Apply action; do not claim that editing changes CAD until the subsequent slice is qualified.

The snapshot is associated with the source captured at Run. Switching or editing source makes it read-only; a new Run or connection change invalidates observations. A refresh or Apply must explicitly resolve the same generated document. No rewriting Python or silent changes to existing CAD tabs.

## Acceptance

- Validate stable document identity/revision, unique rows, display values and metadata. Unit tests cover malformed replies and editability, pending edits and revert.
- Actual parameter_box and FlexBenchDog through the same executable: verify returned table against independent SolidCraft inspection and source/earlier document preservation. Render the parameter table in the actual workbench; keep existing GUI acceptance.
- Both platforms; no new dependencies or CAD operation-specific model implementation. No custom memory allocator or other infrastructure work in this change.

## Second slice: Apply to new CAD tab

Retain the previous workbench's non-destructive Apply behavior. Use the same execution worker, not a second runtime, copied CAD geometry or temporary staging format. Before creating a tab, re-read the exact previously observed CAD document; its revision and parameter table must match the pending draft. Capture the same source text and identity that produced that document. Run that source again into a distinct empty document using the ordinary model path. Read the new native parameter rows, require matching named inputs and units and unchanged nonliteral expressions, then send one document-targeted parameters.change batch with the desired finite independent literal values. Carry forward previously confirmed literal edits on repeated Apply, even though the source still contains its defaults. If regeneration already yields all desired values, no parameter change is necessary. Never write Python source or any earlier CAD tab.

Accept only an error-free batch response and independently read back confirmed named parameter values, expressions and units. Inspect the final document and verify the inventory. On a stale initial binding, refuse before document creation. On failure after creation, explicitly report the possible partial new tab; do not retry. Preserve the pending draft as unconfirmed on failure. As before, this is a trusted local source workflow, not a sandbox or guaranteed deterministic replay of arbitrary Python side effects.

Acceptance: unit tests for stale revision/table, malformed batch and rebuild-error response, derived inputs and repeated Apply carry-forward. Actual parameterized GUI: source edit 60→80, pending 90 then revert, Apply width=90 and wall=4, repeated Apply wall=5 retaining width=90. Independent CAD inspection of all three documents and exact source preservation; 56980, 70520 and 68000 mm³ respectively. Existing FlexBenchDog and prior regressions remain. No new dependency or delivery architecture.
