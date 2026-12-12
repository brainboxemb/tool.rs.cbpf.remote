# I018 — Support basic native primitives (#47)

## 1. Purpose

Extend real model execution to Box, Sphere and Cylinder without adding a second CAD modeling API.

## 2. Change and requirements

The application authorizes new independent solids only. CBPF supplies the native command and geometry arguments; SolidCraft validates and constructs the geometry. Remote supplies the new document target.

| Native operation | Supported arguments |
| --- | --- |
| `solid.box` | Length, width, height, either corner or center, operation and optional body name. |
| `solid.sphere` | Radius, center, operation and optional body name. |
| `solid.cylinder` | Diameter, height, base, axis, operation and optional body name. |

Reject unknown keys, ambiguous box placement, operations other than new, and native commands outside the supported set. Parameters, booleans and document/file commands remain unsupported.

Compare exact actual callbacks with the pinned S125 reference. Use the existing independent CAD measurement client. Geometry checks use the predeclared relative tolerance of 10⁻⁶ and absolute floors of 10⁻⁵ mm³ for volume and 10⁻⁶ mm for bounds. Exact independent measurement comparison remains a separate check.

## 3. Acceptance criteria

- Centered Box 20 × 30 × 40: one closed body, volume 24,000 mm³, bounds [-10,-15,-20]–[10,15,20] mm.
- Sphere radius 10 at [5,6,10]: volume 4,000π/3 mm³, bounds [-5,-4,0]–[15,16,20] mm.
- Cylinder diameter 10, height 20: volume 500π mm³, bounds [-5,-5,-10]–[5,5,10] mm.
- The pinned parameter_box is refused before a document is created. Existing documents and model source remain unchanged.
- The pinned native requests match, exact independent measurement comparison passes, and both platforms pass actual CLI and GUI regressions.

## 4. Status and verification history

PR #70 passed both platforms and was merged into DEV. The earlier cylinder failure was traced to decimal JSON conversion; the transport regression preserves the exact value without relaxing geometry tolerances. See [I018-01](../reports/I018-01.md). This verifies primitive behavior in the historical I023 delivery architecture, not the single-EXE product.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0018-primitives.md).
