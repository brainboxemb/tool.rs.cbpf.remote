# I020 — Lean prepared build image (#58)

## Goal

Reduce image transfer and startup overhead without weakening ordinary build/test acceptance. Compare the current qualified Remote image (692571241 bytes, measured fresh pulls 10.72–26.29 s) with SolidCraft v0.3.13 (350347589 bytes, 7.29 s). Target <350 MB and <7 s pull; measure actual results, not estimates.

## Method

Record baseline layer sizes, registry transfer bytes, directory sizes, Rust components and installed system packages. The build image does not run desktop CAD or GUI tests. Test removal of Mesa/OpenGL runtime packages and unnecessary compiler components; retain only dependencies actually required by locked Cargo and application/unit-test execution. Use minimal Rust 1.99.1 instead of copying a default installation with documentation and tools. Keep existing compiler/profile semantics, same workspace path and standard Cargo fingerprints. Remove only verified unnecessary registry cache/archive files; offline rebuild must still work. No dependency, model or GUI feature change.

The candidate must build the real source and run all current application tests and source tooling tests offline on a fresh runner, and prove only workspace artifacts rebuild. Record binary size and dependency/link inventory, image inspect size, compressed layer sizes, cold pull and full container invocation. Existing qualified pin remains untouched until the candidate is verified. Full native Windows/Linux CAD and GUI tests remain separate. Use the existing maintenance workflow and a temporary trusted branch, not new permanent infrastructure. If a smaller image fails qualification, retain the previous image and document why.

## Acceptance

Same locked dependency graph and debug assertions, actual app tests, tooling tests and CLI, no SolidCraft or graphical driver installation for normal build. Compare measured build/test, image bytes, pull and end-to-end job. Do not equate reported image size with compressed network bytes. Record remaining costs and any failures before integration.

## First lean candidate result

Run 48340937758 measured 574882950 compressed layer bytes and 574896041 reported image bytes, pull 12.53 s. System layer fell from 196441631 to 103650565 compressed bytes; system packages fell from 211 to 161, and no Mesa/GL/DRM/system LLVM packages remain. Rust was already minimal; removing optional components did nothing. All 59 tooling tests passed. Offline application build failed because Cargo still requires the crate archive cache (accesskit 0.25.2 could not be downloaded with offline enabled), despite extracted sources and compiled artifacts. Restore the archive cache; no bypass of offline qualification. Remove the no-op Rust component cleanup. The failed candidate must not be pinned. First run 48340769040 also exposed an OCI manifest-index handling bug; the corrected registry helper resolves the Linux amd64 child manifest and has two unit tests.

## Archive-only and compression comparison

Run 48341899761 removed only extracted registry sources from the original qualified image (170 MiB), retaining the 25 MiB archive cache. Cargo reconstructed the sources offline; 167 fresh artifacts, only workspace crates rebuilt, 31 app tests and CLI passed. Build 2.552 s, tests 3.714 s, container invocation 12.01 s. Thus registry sources may be omitted at image construction, but the crate archive cache may not. Compare a new candidate omitting extracted sources with both standard gzip and OCI zstd level 10 output, using the same Docker recipe and build cache. Compression is standard OCI transfer format, not a custom Cargo cache. Verify both on independent hosted runners, including actual offline app and standalone library tests. Do not select zstd unless the actual runner can pull and use it. If selected, update independent maintenance publication to use the same verified format; no change to ordinary build workflow or application.
