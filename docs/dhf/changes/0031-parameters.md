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

## Next slice

Implement Apply to a new CAD tab with exact source and document binding, using the existing execution path and document-targeted batch parameter change. Qualify failed rebuilds, actual readback and original preservation before exposing Apply. Review the existing workbench behavior rather than adding the old separate staging runtime.
