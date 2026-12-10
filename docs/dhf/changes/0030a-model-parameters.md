# I030a — Model parameter declarations

## Purpose

Execute authored CBPF parameter declarations before geometry creation, without implementing parameter editing or a second expression evaluator.

## Change and requirements

Use the existing pinned CBPF parameter_box model and connector fixture. Allow only parameters.add with exact name, expression and unit fields before the first geometry command in the explicitly selected new document. Preserve the observed body inventory when a declaration response has no bodies. Pass the original expression unchanged; CBPF validates the declaration response. Do not add dependencies, a new runtime or a GUI parameter editor. Initially qualify mm and unitless declarations only.

## Acceptance criteria

- Exact six-callback parity with the pinned example: five declarations and one box.
- Independently inspect user and all parameters in SolidCraft. Expected user names and values: width_mm=60, wall_mm=3, inner_mm=54, height_mm=10 (mm), scale_ratio=2 (unitless); no unused_mm, no cycles or errors.
- One closed body, volume 30780 mm³, bounds [-27,-28.5,-5] to [27,28.5,5]. Earlier documents and source remain unchanged.
- Reject malformed declarations, late declarations and unsupported native commands. Retain all previous tests.

## Status

Proposed implementation for issue #92. Full Linux and Windows qualification is required before integration. Parameter editing remains I031.
