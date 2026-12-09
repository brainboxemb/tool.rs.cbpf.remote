# I018 — Basic native primitives (#47)

## Goal

Extend the trusted source/editor path to ordinary Box, Sphere and Cylinder models without introducing a second CAD modeling API.

## Design

Separate native operation support from model-run coordination in model_run/operations.rs. Permit only independent new solid.box (corner or center), solid.sphere and solid.cylinder with their actual S125 native parameter keys. Preserve explicit worker-owned document targeting. Leave geometry validation to CBPF/native engine. Do not support file/document commands, implicit target, boolean or parameters.add yet.

Use the qualified pinned source examples absolute_sphere and cylinder_z and a centered Box. Their reference requests and expected geometry are documented in issue #47. Define geometric tolerances from existing CBPF verification before running the native checks. Replace the old unsupported Sphere negative test with the pinned parameter_box example (parameters.add first); it must fail before any new tab. Keep invalid-source and unknown-target checks. Reuse existing independent reference client and preserve all previous documents.

Linux first, then both platforms with existing real CLI and GUI regressions. No old Runtime or new external dependency. Measure actual end-to-end execution and incremental builds. Prove Cargo reuse separately with fresh artifact flags, not rare cold-build comparison.

I017 DEV passed both platforms. I019a/b established scoped CI and prepared Linux build/test; I019c maintenance is merged, its separate DEV result must pass before I018 integration.

## Verification tolerance fixed before implementation

The pinned S125 CBPF source (543063d153e0f0b36a35adb1716dffb1efd66c16), tests/native_legacy/test_solidcraft.py::test_real_solidcraft_shape, verifies the same absolute_sphere and cylinder_z cases using pytest.approx(volume, abs=1e-5), pytest.approx(coordinates, abs=1e-6). Match the effective pytest tolerance (relative 1e-6 unless disabled, with the stated absolute floor): abs(actual-expected) <= max(abs_floor, 1e-6*abs(expected)). Require exact body count and identity and closed body, and preserve previous documents. Sphere volume 4000*pi/3, bbox [-5,-4,0]–[15,16,20]; cylinder 500*pi, bbox [-5,-5,-10]–[5,5,10]. These thresholds are fixed before executing native tests, not adjusted after failure.

I020 image optimization integrated in DEV; resume functional work on this separate branch. Exact S125 fixtures: solid.sphere {radius:10,center:[5,6,10],operation:new,body_name:Sphere}; solid.cylinder {diameter:10,height:20,base:[0,0,-10],axis:Z,operation:new,body_name:Cylinder}. parameter_box first native command is parameters.add, so refusal before document creation remains the negative test. Centered Box uses source Box(20,30,40), expected bbox [-10,-15,-20]–[10,15,20], volume 24000. No native command translation in host.

## First cross-platform result and diagnostic follow-up

Run 48346351479: centered Box and absolute Sphere passed geometry and previous-document preservation on both platforms. Cylinder command succeeded on Linux (0.848 s) and Windows (2.437 s), but the subsequent independent measurement assertion failed on Linux and the Windows fixture stopped at the same check. Cause unknown: distinguish body inventory, actual geometry, activation-dependent inspection and JSON numeric representation. Preserve both measurements in a failure artifact and assertion message; do not retry writes or change tolerances until the difference is understood. No production change in this diagnostic commit.

## Resume on the I023 embedded-worker baseline

Preserve the old branch and its failed results; do not merge its obsolete CPython product path. The diagnostic run 48347912095 shows exactly one binary64 ULP difference in cylinder mass_g (body and total) on both Linux and Windows: Remote 2.026327261565416 versus independent 2.0263272615654158. All other measurement fields were identical. The transport parses JSON via serde_json without its float_roundtrip feature. Hypothesis: decimal-to-binary conversion changes the reported value by one ULP. Add a raw wire-reply regression using that literal and assert its binary64 bits and JSON roundtrip. Enable the existing serde_json float_roundtrip feature in the control crate if needed, without changing package versions or relaxing comparison. Keep exact independent measurement comparison and the previously fixed geometry tolerances. The regression and real desktop checks must confirm the hypothesis; do not claim a kernel fault or a fix before evidence.

Port the narrow primitive allowlist and old tests from the preserved branch to current DEV. Also reject simultaneous box corner/center; do not duplicate numeric geometry validation. Use the actual pinned connector fixtures to compare embedded worker Sphere and Cylinder requests and responses. Include exact pinned sphere/cylinder and parameter_box files in the portable qualification package (parameter_box is explicitly an unsupported negative fixture, not a supported example). Keep centered Box(20,30,40) and the existing absolute box editor regression. Verify the three additional models from the relocated app without system Python, preserving previous documents and source. No interpreter or build architecture change; both native platforms before merging.
