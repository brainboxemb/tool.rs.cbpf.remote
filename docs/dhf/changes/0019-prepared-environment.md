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
