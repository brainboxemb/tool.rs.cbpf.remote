# I020 — Lean prepared build image (#58)

## Goal

Reduce image transfer and startup overhead without weakening ordinary build/test acceptance. Compare the current qualified Remote image (692571241 bytes, measured fresh pulls 10.72–26.29 s) with SolidCraft v0.3.13 (350347589 bytes, 7.29 s). Target <350 MB and <7 s pull; measure actual results, not estimates.

## Method

Record baseline layer sizes, registry transfer bytes, directory sizes, Rust components and installed system packages. The build image does not run desktop CAD or GUI tests. Test removal of Mesa/OpenGL runtime packages and unnecessary compiler components; retain only dependencies actually required by locked Cargo and application/unit-test execution. Use minimal Rust 1.99.1 instead of copying a default installation with documentation and tools. Keep existing compiler/profile semantics, same workspace path and standard Cargo fingerprints. Remove only verified unnecessary registry cache/archive files; offline rebuild must still work. No dependency, model or GUI feature change.

The candidate must build the real source and run all current application tests and source tooling tests offline on a fresh runner, and prove only workspace artifacts rebuild. Record binary size and dependency/link inventory, image inspect size, compressed layer sizes, cold pull and full container invocation. Existing qualified pin remains untouched until the candidate is verified. Full native Windows/Linux CAD and GUI tests remain separate. Use the existing maintenance workflow and a temporary trusted branch, not new permanent infrastructure. If a smaller image fails qualification, retain the previous image and document why.

## Acceptance

Same locked dependency graph and debug assertions, actual app tests, tooling tests and CLI, no SolidCraft or graphical driver installation for normal build. Compare measured build/test, image bytes, pull and end-to-end job. Do not equate reported image size with compressed network bytes. Record remaining costs and any failures before integration.

## Separate size-profile comparison

Baseline inventory run 48340937758 measured 692558197 compressed layer bytes: Rust toolchain layer 213642347, system package installation 196441631, precompiled dependencies/registry 228931568. Rust already contains exactly the minimal cargo/rustc/rust-std components. Directory allocated bytes: toolchain 621551616, target 660406272, registry source 178061312, index 23252992, archives 25346048. The first lean package candidate built at 574896041 reported bytes; qualification pending. The 350 MB target cannot be reached merely by removing Mesa.

Compare separately a Cargo CI-only profile that uses opt-level=s and codegen-units=1 for non-workspace dependencies. Keep local workspace opt-level=0, debug assertions and overflow checks enabled. This changes dependency code generation, not product API or dependency selection. It is an experiment, not an accepted equivalence to the previous profile; ordinary prepared build/test and full native regression acceptance remain necessary. Measure registry layer bytes, executable size, construction cost and actual source build/test. Do not select solely on size if tests fail or build time regresses materially.

## First lean candidate result

Run 48340937758 measured 574882950 compressed layer bytes and 574896041 reported image bytes, pull 12.53 s. System layer fell from 196441631 to 103650565 compressed bytes; system packages fell from 211 to 161, and no Mesa/GL/DRM/system LLVM packages remain. Rust was already minimal; removing optional components did nothing. All 59 tooling tests passed. Offline application build failed because Cargo still requires the crate archive cache (accesskit 0.25.2 could not be downloaded with offline enabled), despite extracted sources and compiled artifacts. Restore the archive cache; no bypass of offline qualification. Remove the no-op Rust component cleanup. The failed candidate must not be pinned. First run 48340769040 also exposed an OCI manifest-index handling bug; the corrected registry helper resolves the Linux amd64 child manifest and has two unit tests.

## Combined lean candidate

The restored-archive package-only candidate 48341667264 passed 59 tooling tests, 31 app tests, 167 fresh artifacts and actual CLI (build 1.050 s + tests 3.079 s); reported image 599778723 bytes, compressed 599765691, pull 10.49 s. The size-profile candidate 48341688215 passed the same checks (1.102 + 3.196 s), image 579920699 bytes, compressed 579906973, executable 15726992 bytes instead of 51105288. Both jobs were red after successful execution because the candidate-pin output directory had been created by root in the mounted workspace; the non-root host could not write image.json. Pre-create build-evidence on the host as in the existing maintenance workflow. Do not label those runs fully green.

Combine the proven offline source reconstruction (48341899761), lean package list and CI-only size-optimized external dependencies. Remove libxkbcommon-dev as a separate final check: the actual application ldd output needs only libc/libm/libgcc_s, but locked dependency compilation might still require the development library, so qualify a fresh image build. Keep pkg-config and gcc; no product feature change. Verify independent transport and execution package tests too. Compare with archive-only gzip/zstd experiment before selecting an immutable candidate. No production pin change during experiments.
