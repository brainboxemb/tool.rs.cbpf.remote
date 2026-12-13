# I114 — Collect package-local font notices (#296)

## Goal

Extend executable-bound license evidence for the bundled font resources, without asserting public redistribution clearance.

## Scope

Cargo.lock pins epaint_default_fonts 0.37.0. Its upstream tag includes five nested notice files under fonts/; the current collector sees top-level files only. Collect those five exact relative paths for that registry package/version from the actual compiler-identified package directory. Preserve bytes, SHA256, and existing path-containment checks. Record path-specific missing/unreadable notices for review, and flag unreviewed versions. Do not copy font binaries, infer that optional fonts are linked, follow arbitrary nested directories, fetch external material during CI, or clear any remaining resource/legal review. The dependency and application are unchanged.

## Acceptance

- Unit tests prove exact file allowlist, hashes and bytes, missing notice flags, unknown versions and unchanged ordinary package behavior. Preserve all existing inventory tests and review items.
- Standard Linux and Windows produce the executable-specific notice evidence; isolated engine remains independent. No public binary release, dependency change or MAIN promotion.
