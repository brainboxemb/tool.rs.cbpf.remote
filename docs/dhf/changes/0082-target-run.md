# I082 — Project target Run and Apply (#217)

## Goal
Use one ordinary workbench Run/Apply owner for named entries and shared CBPF imports, with no new execution authority.

## Change
Reconcile I073 and I080 in a draft. Capture the selected target and exact loaded descriptor source. Run from a helper tab in a loaded named project opens the selected entry using the ordinary editor owner; a standalone file outside the project remains independent. Refuse an unloaded/stale named project, dirty settings, invalid selection, or pending parameter edits. Apply never changes the active source; its exact captured editor revision must match the previous Run. Include descriptor bytes and selected relative entry in the project import fingerprint, with ordered helper bytes and root. Keep the existing CBPF helper resolver. Detect changed descriptor/target in the owner before submission; changed helper fingerprint before callbacks. Do not execute agent source or infer trust from project selection. This is a fixed-fixture draft with I073's existing unresolved trusted-local policy; no product integration or release until that gate is resolved.

## Tests
Schema 1 retained; two schema 2 named entry files with shared helper, select both, capture exact entry and descriptor, refuse stale Apply, verify unchanged source files and editor drafts. Existing actual CAD Run/Apply/Apply/Run and MCP reads must remain. Add actual fixed-fixture named target model Run and parameter Apply on both platforms with independent measurement; inspect distinct entries and previous documents. No new dependencies, runtime or test framework.
