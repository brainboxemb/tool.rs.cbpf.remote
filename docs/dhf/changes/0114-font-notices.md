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

## Actual package observation and notice correction

Linux artifact 16666358156 from 49090523136 contains all five exact nested notice texts, independently rehashed. The installed registry package lacks top-level crate license text. The generic missing-package-local wording is now misleading once the nested notices exist: retain a specific top-level-text review item instead. Add the exact MIT and Apache license texts from the pinned egui 0.37.0 source commit 841a328ba2dd8f6996beb7189ebb7fc00e668a2a to the existing project notice directory, with verified Git blob identities and provenance. Do not treat these as files actually present in the registry package or remove the package-level review item. No font files or legal clearance.

### Exact checkout bytes

The recorded upstream Git blobs identify exact bytes, not just text normalized to LF. Preserve `LICENSES/*.txt` without Git text conversion on every platform. Verification must compare the five pinned upstream notice checkout files against their recorded Git blob IDs. The collector continues to hash and copy the actual bytes and retain unresolved review items.
