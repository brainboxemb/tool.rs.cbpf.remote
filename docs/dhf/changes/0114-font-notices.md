# I114 — Collect package-local font notices (#296)

## Goal

Extend executable-bound license evidence for the bundled font resources, without asserting public redistribution clearance.

## Scope

Cargo.lock pins epaint_default_fonts 0.37.0. Its upstream tag includes five nested notice files under fonts/; the current collector sees top-level files only. Collect those five exact relative paths for that registry package/version from the actual compiler-identified package directory. Preserve bytes, SHA256, and existing path-containment checks. Record path-specific missing/unreadable notices for review, and flag unreviewed versions. Do not copy font binaries, infer that optional fonts are linked, follow arbitrary nested directories, fetch external material during CI, or clear any remaining resource/legal review. The dependency and application are unchanged.

## Acceptance

- Unit tests prove exact file allowlist, hashes and bytes, missing notice flags, unknown versions and unchanged ordinary package behavior. Preserve all existing inventory tests and review items.
- Standard Linux and Windows produce the executable-specific notice evidence; isolated engine remains independent. No public binary release, dependency change or MAIN promotion.

## Source identity

Cargo.lock registry package checksum: `cfc1cc505827f4c23eedc297975a0fd038268d41293f389dd8ff3b574aefab19`. Reviewed upstream [egui 0.37.0 package](https://github.com/emilk/egui/tree/0.37.0/crates/epaint_default_fonts) and its Cargo include list and embedded byte declarations. The notice set is intentionally conservative about optional monochrome emoji fonts. Keep the existing top-level license review flag when no top-level text was collected; nested font notices are not a substitute for crate-level licensing. Unknown versions or registry identities remain review items.
