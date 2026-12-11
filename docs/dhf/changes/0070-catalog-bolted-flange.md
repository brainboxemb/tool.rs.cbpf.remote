# I070 — Catalog Bolted Flange reproduction (#195)

## Goal
Reproduce the maintainer's failed parameter read on the exact standalone source from the catalog, without changing production modeling behavior or weakening revision checks.

## Verification specification
- Source: `brainboxemb/2026-011-04.cad.cbpf.catalog`, commit `6a2fce2ec734004a17aaa72556beea69b4b5009f`, `models/basic/bolted_flange/cbpf/model.py`, blob `5135ff31abeada8a62fb86d3c5486809e00d2055`.
- Expected: one closed body; volume 87289.15187999241 mm³ ±0.01; bounds [-50,-50,0] to [50,50,26] mm ±0.0001; eight named user parameters equal to the independent catalog expected values, including units. Catalog expectations: `models/basic/bolted_flange/verify/model.expected.yml`, blob `eced16ebdf40fc6c341e41a6a385488b69aa0d71`.
- Use the existing actual Remote CLI and SolidCraft document-targeted control fixture. Independently inspect the generated document and compare Remote's revision-bound parameter snapshot. Retain the observation and parameter error before asserting success. Earlier documents and original source must remain unchanged.
- This is not a full catalog verification of all cylindrical walls or hole rays, nor does it test project imports. The current Remote pin (CBPF S125, SolidCraft 0.57.0) is older than catalog S138 / SolidCraft 0.61.0. Reproducing the source on the older pin does not qualify the current catalog pair. Coordinate dependency upgrade separately with the WASM execution migration.

## Changes
Add the unmodified pinned source as a verification fixture and a new executable acceptance row CAD-013. No production changes.
