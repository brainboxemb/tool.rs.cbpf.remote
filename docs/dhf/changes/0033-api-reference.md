# I033 — Version-matched CBPF API reference (#113)

## Purpose
Restore Help > CBPF API reference using the original Remote read-only reference browser (change 0219). Use the existing upstream generated documentation, not a second API inventory or online lookup. Reference browsing must never execute source or issue a CAD command.

## Source and build
The frozen CBPF submodule is S125 source 543063d153e0f0b36a35adb1716dffb1efd66c16. Upstream immutable build commit 5b0dfa12180d21a1d7b40c9ae360e5ca183852de, step0125/docs/modeling.json (blob a58fa55dd982cf390698085148b420d7cbfedbfb, 1,227,898 bytes), contains 165 operations and ten geometry types. The matching step0125/manifest.json blob f51f94879b2b6174b6e512d3926d50acbf4c5346 records the exact source SHA and five passing gates. Retain the artifact unchanged plus its provenance, with .gitattributes -text for exact checkout bytes. No network at build/run time beyond existing pinned source acquisition. Verify Git blob SHA, schema, step and source identity before the existing product build, using the existing Python build module. Pass the verified revision to Cargo as a compile-time environment value; the catalog checks it against its provenance. Bare local Cargo builds without this preflight remain usable but label the reference unverified and do not display entries. Do not change the prepared image or frozen library build script, or add dependencies. Update this artifact together with the CBPF pin on future upgrades.

## Browser
Use the previous reference_catalog.rs search ranking and reference_ui.rs behavior with the new source-only artifact. Parse once on demand; keep one catalog as the read-only authority for later Assistant access. Search by name, exact operation ID, signature and category; stable ID resolves ambiguous names. Show signature, description, parameters, return type, usage/examples and geometry type definitions. Copy is explicit; do not insert into source. Show source SHA/step and matched/unavailable state. Keep existing workbench layout and one executable.

## Acceptance
Verify artifact bytes and exact source pin; reject modified bytes, mismatched source and invalid metadata. Test Box, ambiguous move, geometry types, search/category and exact lookup. In the actual workbench, open the browser, search and select Box, render its signature, verify copy without changing editor source or sending CAD commands. Reuse existing GUI smoke and clipboard checks. Qualify Linux and Windows; extend executable-specific report. No Assistant changes or independent runtime.

## Status
Design recorded before implementation. I032 PR passed and merged; permanent DEV tracked separately.
