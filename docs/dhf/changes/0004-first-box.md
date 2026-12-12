# I004 — First CAD model (#11)

## 1. Purpose

Prove that Remote can create a CAD body in a new SolidCraft document without altering existing work.

## 2. Change and requirements

The historical command is `--solidcraft-box PORT TOKEN_FILE`. Reuse the I003 authenticated connection.

| Operation | Purpose |
| --- | --- |
| `document.list` | Record existing document IDs. |
| `file.new` | Create a separate unsaved tab. |
| `inspect.measure` | Confirm the new tab is empty. |
| `solid.box` | Create a 20 × 30 × 40 mm box in that tab. |
| `inspect.measure` | Verify geometry. |
| `document.activate`, `document.list` | Activate the new tab and confirm prior tabs remain. |

Use the host-owned document ID in the outer request parameters, not in the geometry arguments. Read commands have a two-second deadline; writes have a ten-second deadline.

Return a JSON result containing the target, measurement and timings. On failure, stop without retrying, deleting or rolling back a tab. A timed-out write may have taken effect.

## 3. Acceptance criteria

- The new active tab is unsaved and contains one closed body with bounds [0,0,0]–[20,30,40] mm and volume 24,000 mm³.
- Independent reference measurements use ±0.001 mm per bound coordinate and ±0.001 mm³ for volume.
- The original 5 × 6 × 7 mm body, its revision and document inventory remain unchanged. An unknown target is refused.
- Mock tests verify exact target selection and no retry after refusal. Run real checks on both platforms.

## 4. Status and verification history

Historical first CAD fixture, not a general modeling API. The diagnostic gap in failed-step reporting was addressed in I009. See [I004-03](../reports/I004-03.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0004-first-box.md).
