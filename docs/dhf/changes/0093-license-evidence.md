# I093 — Record third-party license evidence (#252)

## Goal

Collect reproducible license evidence for the actual Standard executable. A source MIT license does not by itself establish the rights to redistribute all linked or embedded material.

## Scope

- Retain the exact upstream CBPF MIT, RustPython MIT and RustPython Lib/PSF-LICENSE texts from the pinned revisions. Record their origin and Git blob identity. Do not remove existing notices.
- Extend the existing Cargo compiler evidence with the package manifest path from each compiler-artifact message. Use the successful build (not the whole lockfile, test dependencies or inactive Wasmtime graph) to enumerate packages and their license declarations. Include build-time packages conservatively; the inventory does not claim that every package is linked. Collect manifest-declared license files and ordinary top-level license/notice/copyright files from those packages, retaining original bytes and recording hashes. Do not download or execute additional dependency code. Keep missing/unreadable declarations and texts visible for review.
- Generate the inventory using Python standard library in the existing verification module. Run it against the final Standard executable build evidence, including the restored-source build when performance is selected. Bind the report to the executable SHA-256. Store collected files under build-evidence/license-evidence; do not make a new runtime or dependency. Do not bundle the installed SolidCraft desktop or test OpenGL drivers in a release.
- Record outstanding embedded-resource and transitive native library checks separately. Inventory is evidence, not an automatic legal clearance or public release gate. No change to source admission, CAD behavior or existing tests.

## Acceptance

1. Unit tests cover duplicate compiler artifacts, package identity, declared file outside package root (record for review, do not read), missing declarations/files, explicit license-file, preservation of bytes and hashes, and stale output replacement.
2. Failed/incomplete compiler evidence cannot masquerade as an inventory of a successful executable. Capture exact registry/git package IDs, stable workspace-relative identities for local packages, file paths relative to package root and executable hash; no absolute source/cache paths in the published inventory. Record other local path identities as review items.
3. Standard Linux and Windows checks produce distinct inventory artifacts using existing CI. No isolated-engine job requires the Standard inventory. A missing third-party notice is a review item, not an invented permission.
4. Review the inventory for non-Cargo material (Python standard library, fonts, bundled resources, native libraries). Public release requires review of applicable obligations and current executable-specific verification, separate from maintainer preview and the ongoing MAIN source promotion.

## Reconcile build ownership and evidence lifecycle

The Standard executable can be produced by a build-only scope. Collect the inventory in the successful build owner (or after the restored-source build in the explicit performance task), rather than making it depend on application tests being selected. Clear stale Standard license evidence at the start of each CI invocation, including a secure-only invocation; the secure owner must neither import the collector nor require Standard evidence. Preserve I104's independent GUI startup. Record collection duration separately from Cargo. Add regression coverage for a build-only Standard scope, the restored performance artifact, stale output removal and secure-only independence. Retain all existing notice review flags and do not claim public distribution clearance.
