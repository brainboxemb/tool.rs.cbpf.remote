# I011 — Evaluate the shared Forge Runtime (#26)

## 1. Purpose

Investigate whether the shared Runtime can execute an actual CBPF Box and forward native commands to SolidCraft.

## 2. Change and requirements

**Withdrawn design.** This change describes a historical experiment, not the current Remote architecture.

Use a pinned Runtime and matching ABI 4 guest through the public Runtime interface. In the first stage, compile an optional consumer and run a fixed named Box with a synthetic handler. Verify the exact guest identity and native requests, including denial and recovery.

In the second stage, the existing CAD connection owns the socket and the explicit new-document target. The execution service forwards only the permitted native calls. It cannot select existing documents or retry uncertain writes.

Keep the ordinary app build independent of the experimental dependency. Measure preparation, first and repeated execution, build cost and artifact size separately.

## 3. Acceptance criteria

- The pinned dependency and guest are traceable; the generated lock is reviewed.
- The opt-in consumer returns the actual CBPF result, with exact callback order and denial/recovery.
- Real desktop verification checks a closed 24,000 mm³ centered box, new unsaved tab and preserved original geometry and revision.
- The ordinary build and tests pass. Verify the integrated consumer on both platforms.

## 4. Status and verification history

The experiment was integrated, then its product direction was withdrawn in [I013](0013-independent-execution.md). Do not restore Forge Runtime, Wasmtime or guest distribution. See [I011-01](../reports/I011-01.md) through [I011-04](../reports/I011-04.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0011-cbpf-runtime.md).
