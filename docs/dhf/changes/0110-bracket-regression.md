# I110 — Permanent Bracket desktop regression (#288)

## Goal

Retain the original catalog Bracket desktop failure as a permanent regression after the S154 dependency update.

## Change

Reuse the exact I095a catalog source and independent geometry verification in Standard control. Run once in the existing disposable desktop fixture, with the original source and earlier CAD documents preserved. Confirm closed volume, bounds, both through holes, saved/reopened geometry and width and diameter edits. Record a separate executable report case CAD-014; missing, partial or incorrect evidence must not pass. Preserve the old world-ray observation for diagnosis only. It is not a geometry oracle and is not required to match the CLI.

## Acceptance

- Exact original fixture blob add45b8c4f874012148e0a9455dcd1916db3d7fd and unchanged I095a control verification.
- Standard Linux and Windows control and full report pass, including all existing cases. Negative report tests reject missing or incorrect geometry and edit evidence.
- Independent Secure Engine remains unchanged. No production code, runtime, dependency, execution authority, geometry tolerance or MAIN changes.
