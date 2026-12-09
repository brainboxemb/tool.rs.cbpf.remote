# I020 — Reduce dependency-image size (#58)

## 1. Purpose

Reduce prepared-image transfer and startup cost without weakening ordinary build and test checks. The research targets are less than 350 MB of image transfer and a pull below seven seconds.

## 2. Change and requirements

Inventory image layers, system packages, Rust components and Cargo dependency storage. Remove only components not required for actual locked offline builds and tests. The image does not run GUI or SolidCraft checks.

Compare a compact CI-only dependency code-generation profile and compressed OCI layers. Preserve debug assertions and overflow checks; do not change native debug or product dependency selection.

Use the existing image-maintenance workflow. Keep the previous pin until a fresh runner verifies the exact candidate. Keep image-specific tooling separate from ordinary product build logic.

## 3. Acceptance criteria

- The exact candidate passes source tooling, application, CLI, transport and independent execution tests offline.
- Cargo reports external artifacts as fresh; only the required workspace crates compile.
- Record compressed registry bytes separately from local image size, plus construction, pull, startup and build/test times.
- Do not publish a failed candidate as qualified. Native GUI and real CAD verification are unchanged.
- Compare measured results against both research targets without claiming an unobserved speedup.

## 4. Status and verification history

The selected lean image was independently qualified and reduced registry layer bytes by 39.5%. It did not meet either research target. Earlier failures and measurements remain in [I020-01](../reports/I020-01.md) and the original change history.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0020-lean-image.md).
