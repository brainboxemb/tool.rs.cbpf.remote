# I103 — Single and named project targets in one form (#272)

## Goal
Display a single Default target and named targets in the same Project pane without an explicit schema-conversion button. Loading or looking at a project must not change its YAML or mark the form dirty.

## Evidence
The screenshot shows Default/model.py with unsaved settings. The current catalog Bracket descriptor and I097 fixture are schema 1 with an empty import list, blob c9d2b1b7fd9c49431606210dd3a3e361ea64d26f. The old Use named targets button converts exactly that entry to a schema 2 Default target. The local file and physical click sequence are not confirmed.

## Change
Show Targets and Default for schema 1 without mutating the draft. Only an explicit Add target creates a second named target and converts a schema 1 draft to schema 2. A draft originating from schema 1 returns to schema 1 if removal leaves one target named Default; retain an edited entry and import paths. Do not normalize an existing schema 2 descriptor or a single target with an intentional non-default name. Keep the existing target order, validation, explicit save, external-change guard and execution admission. No new dependencies or automatic execution.

## Acceptance
Idle render remains clean for both schemas and themes. Test add/remove reversal, edited entry preservation, existing schema 2 retention, named target order and intentional valid schema 2 save. Blank entries fail validation. Verify unchanged original YAML until explicit save. Focused Standard checks followed by both-platform integrated GUI checks.
