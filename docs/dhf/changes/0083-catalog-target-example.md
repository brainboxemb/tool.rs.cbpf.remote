# I083 — Catalog project example (#219)

## Goal
Keep the HUB75 example aligned with the actual published catalog variants.

## Change
Catalog DEV 14284b573cf9a4ce51a5efc4de27da65e9d2ea36, models/components/hub75_frame_coupler/ci.yml, declares ten variant sources. The published Center is center/variants/plain.py (reference_pattern=False); center/model.py is the reference-pattern source. Correct the example. All other entries match the CI variant sources. Do not edit the catalog, model source, execution or build code.

## Test
Compare the ten relative paths in the example with the exact catalog variant paths and confirm they exist. Documentation-only change; no new model execution claim.
