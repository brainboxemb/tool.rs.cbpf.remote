# I019a — Run CI tooling directly from source (#50)

## 1. Purpose

Remove repeated internal package installation and unrelated checks from ordinary CI.

## 2. Change and requirements

Run the existing Python modules through PYTHONPATH. Install only pinned external tooling dependencies. Keep package metadata, and validate source imports and declared dependency relationships without building internal wheels.

Refine task selection: tooling-test changes run tooling tests; verifier changes run the affected verification; changes to native behavior or the editor Run path retain actual CAD checks. Shared policy and unknown impact require conservative product checks on both platforms. Performance measurements are explicit or part of stable/full checks, not a routine shared-change requirement.

## 3. Acceptance criteria

- Source imports and package dependency checks pass.
- Resolver tests cover ordinary code, transport tests, GUI, native CAD, tooling-only changes and stable/full scope.
- The full existing native desktop and product regression passes on both platforms.
- Record setup and total job time separately; do not weaken actual geometry checks.

## 4. Status and verification history

Historical CI refinement. See [I019a-01](../reports/I019a-01.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0019a-source-ci.md).
