# I018 — Basic native primitives (#47)

## Goal

Extend the trusted source/editor path to ordinary Box, Sphere and Cylinder models without introducing a second CAD modeling API.

## Design

Separate native operation support from model-run coordination in model_run/operations.rs. Permit only independent new solid.box (corner or center), solid.sphere and solid.cylinder with their actual S125 native parameter keys. Preserve explicit worker-owned document targeting. Leave geometry validation to CBPF/native engine. Do not support file/document commands, implicit target, boolean or parameters.add yet.

Use the qualified pinned source examples absolute_sphere and cylinder_z and a centered Box. Their reference requests and expected geometry are documented in issue #47. Define geometric tolerances from existing CBPF verification before running the native checks. Replace the old unsupported Sphere negative test with the pinned parameter_box example (parameters.add first); it must fail before any new tab. Keep invalid-source and unknown-target checks. Reuse existing independent reference client and preserve all previous documents.

Linux first, then both platforms with existing real CLI and GUI regressions. No old Runtime or new external dependency. Measure actual end-to-end execution and incremental builds. Prove Cargo reuse separately with fresh artifact flags, not rare cold-build comparison.

I017 is merged and PR qualified; its independent DEV run 48326062115 must pass before integrating I018.
