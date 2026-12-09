# I019 — Prepare the CI environment once (#48)

## Goal

Normal development build plus relevant tests within 10 seconds in a prepared environment. Measure end-to-end hosted feedback separately, including runner allocation, image transfer and evidence upload. Do not present an in-job warm benchmark as CI duration.

I017 DEV run 48326062115: Linux build job 133.4 s, Windows 216.8 s, total workflow approximately 233 s. Cold build 39.000/85.484 s; source-edit 1.205/3.047 s and app tests 2.705/4.750 s. Repeated Python package builds, GUI dependencies and full scope contribute. The current workflow has no persistent target. User explicitly asks to consider Docker, not only caching.

## Experiment first

Existing released SolidCraft image ghcr.io/brainboxemb/cad-solidcraft:v0.3.13 derives from repository brainboxemb/docker.cad.solidcraft at b4616e39fedfe72c4d1eb3c31c4fac6bb4de9987, SolidCraft 0.57.0, Python 3.12. Its CLI smoke passed; historical clean pull of edge from that revision was 8.690 s. Remote needs the desktop and Xvfb, which that CLI qualification does not prove.

Use a branch-only probe to measure actual release pull, inspect executable and dependency availability, and run current Python CI resolver tests directly from mounted sources. Restore the normal workflow before any integration. No package publishing or production change at this stage. Compare Docker environment preparation against current repeated installation, including the image transfer. If needed, use a small derived prebuilt Linux image with Rust and desktop dependencies; build and publish only when its environment inputs change, not with every app edit. Application and changing test source remain mounted outside the image. Compare with standard Cargo in a retained target directory. Do not introduce a custom compiler cache or new build framework.

Native Windows remains separate and qualified; a Linux Docker container is not Windows verification. Do not drop existing integration, geometry or platform acceptance. Separate routine development checks from explicit full qualification and performance measurements. I018 resumes after this direction is established.

## Acceptance

Record actual clean image pull, startup, tool/version inventory, missing desktop dependencies and source-based module test result. Subsequent prepared-environment experiment must execute actual Rust build/test and measure total CI cost, with no claimed 10-second hosted result until observed. No application behavior changes in this investigation.

## Owner correction — independent build image

The ordinary Rust application build must not acquire SolidCraft. Separate a minimal Remote build image from native desktop qualification. Use the existing CAD image only for an explicitly selected integration check after its desktop contract is proven. Stable promotion and changes to actual CAD behavior still require the appropriate geometry checks. Do not select CAD checks for unrelated changes simply because the application uses CAD.

Probe 48330651263 pulled v0.3.13 in 7.29 s (digest sha256:2c4335dd7124c03237e48006608fbdbc591e1a37636e9e37dd05bab011344849); the first container inventory took 6.60 s. Desktop binary exists; Rust, compiler and Xvfb are absent. Source-based module tests ran but one test required installed project package metadata. This is a tooling assumption, not a CAD failure.

Create an independent Remote build image, based on Python 3.12 and a pinned Rust toolchain, without SolidCraft, Mesa desktop setup or CBPF checkout. Bake only stable compiler/dependencies and workspace manifests, not actual Remote sources or tests. Precompile external locked Cargo dependencies with disposable empty workspace targets, remove all local compiled packages, then mount real source and run normal locked Cargo build/test. Inspect Cargo compiler-artifact fresh flags; no claim of cross-run reuse until measured. Measure image construction separately from a prepared run, then measure published-image pull separately before selecting it for ordinary CI. The experimental workflow builds once to qualify the image recipe, not as the eventual application workflow. No package publication yet. Windows stays native. Source package dependency contract is checked against pyproject.toml and actual imports, without requiring wheel metadata; packaging qualification is separate.

## Prepared-image proof and registry experiment

48332131429 passed: 46 tooling tests, 28 app unit and 2 integration tests. 167 fresh Cargo compiler artifacts; only three local workspace crates compiled. Actual build 2.570 s plus tests 4.484 s = 7.054 s. Container command total 14.05 s including startup and tooling tests; image construction 152.94 s and reported size 781351620 bytes. The local image is therefore useful but not yet an end-to-end hosted solution. Pin the observed Rust base digest and publish an experimental immutable SHA-tagged build image in the repository's GHCR namespace, then pull by returned digest on a separate fresh runner. Actual mounted source build/test runs offline and asserts no external artifact rebuilt. This publication is an experiment, not a release or a change to the default workflow. No automatic publishing on untrusted forks. Measure transfer cost before integration.

## Registry result and compact image comparison

48333778656 published and consumed the dependency-only debug image. Digest ghcr.io/brainboxemb/cbpf-remote-build@sha256:490f0911da2da82827b0faa53c501fb55254615bfb94e9a9580ec56e8098d49e. Image size 781353525 bytes, build 141.05 s, push 9.70 s. Fresh runner pull 16.18 s; container run 18.86 s including first startup/46 tooling tests; actual Cargo build 1.721 s and tests 3.445 s = 5.166 s, offline, 167 fresh artifacts and only three workspace crates rebuilt. All 30 app tests passed. Thus the <10 s build/test target is proven on a different runner, but hosted feedback is not <10 s (pull alone exceeds it).

Investigate a compact CI-only profile with CARGO_PROFILE_DEV_DEBUG=0 and CARGO_PROFILE_TEST_DEBUG=0. Debug assertions, optimization and tests remain unchanged; local/native debug profile is untouched. Explicit decision: remove debug symbols in the prepared CI image only, then measure image size, registry pull, startup, binary size and the same actual tests before selecting it. Do not compare this as an identical-debug-profile compiler speedup. If unsuitable, keep first image. No new cache or product dependency.

Compact image result: 48334807853 passed with ghcr.io/brainboxemb/cbpf-remote-build@sha256:8be528ba755dd31f7aed6437f6cd19b90fae7448c6e091e1867558aa2e6d4a5d. Size 692571241 bytes, construction 123.85 s, push 10.59 s, pull 10.72 s, total consumer command 12.19 s, actual build+test 3.969 s. Selected for I019b ordinary CI; compare native profile separately.
