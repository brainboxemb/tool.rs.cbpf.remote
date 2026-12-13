# I111 — Classify changelog-only edits as documentation (#290)

## Goal

Avoid compiling the Standard application or isolated engine when only the root changelog changes.

## Change

The existing planner treats docs/**, AGENTS.md and README.md as documentation-only inputs. Add the exact root filename CHANGELOG.md to that same rule. Do not ignore arbitrary Markdown files, mixed product changes, unknown paths or explicit temporary build selections.

## Acceptance

- Root changelog-only PR, DEV and MAIN paths produce no product tasks or runner matrix when no explicit request is present.
- A changelog plus product source still selects that product's required tasks; a changelog plus unknown path still selects the complete scope.
- Explicit temporary selection and stable promotion expansion are unchanged. Run existing planner and module tests; no new dependencies or change to verification criteria.
