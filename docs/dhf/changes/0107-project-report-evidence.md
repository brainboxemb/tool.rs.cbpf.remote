# I107 — Project report evidence

## Purpose

The full Standard report still requires three ordinary and six named-project tabs, but I105 intentionally adds an independent YAML editor tab. The actual GUI task passes while UI-005, UI-019 and UI-020 fail. I106 adds existing-tab association evidence that must also be represented in the report.

## Requirements

Keep exact fixture counts (four ordinary tabs, two dirty; seven named-project tabs, four dirty). Retain every existing behavior predicate. Add a separate report case for the project panel, automatic association, explicit switch decisions, YAML editing and existing-tab association. Missing or false evidence must fail the corresponding case. No GUI behavior, source admission, CAD validation or Secure Engine changes.

## Acceptance

- Report tests cover exact positive evidence, old counts, missing flags and false flags.
- Full Standard Linux and Windows reports use current fixture evidence; all required cases pass. Do not waive failures or manual cases.
- Secure Engine remains independent.

## Status

Implementation and verification pending. See issue #281.
