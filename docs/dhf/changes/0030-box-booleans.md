# I030 — Model execution: primitive box Boolean operations (#88)

## 1. Purpose

Run the existing CBPF cut, join and intersect examples from the workbench through the same single executable and SolidCraft document lifecycle as I018/I026.

## 2. Scope and implementation

The pinned CBPF source (543063d153e0f0b36a35adb1716dffb1efd66c16) already produces the exact native commands. Use the existing cut, join and intersect examples and their connector fixtures. Do not copy CBPF translation, resolve geometry in Remote or accept arbitrary native commands.

Keep the existing primitive new requests. For solid.box only, also accept join, cut and intersect with exactly one target name from the last successful SolidCraft body inventory in this run. No body_name in a Boolean request, no targets on new, no document selector, no simultaneous corner and center. Reject unsupported names, operations, keys, malformed or foreign targets before transport. The host still creates a verified empty distinct tab only after the first permitted request; all writes name that tab explicitly. Pass the original request and actual response through unchanged. CBPF remains responsible for model semantics and body transitions. Record the observed names only for request scope; do not generate or predict them. Failed writes are not retried. A failed model can leave a partial new tab; earlier tabs are not modified.

No new crate, runtime, interpreter, distributed file or GUI workflow. Parameter declaration/editing, arbitrary combine, sketches, other primitive Boolean operations and project import resolution are not included in this slice. Extend I030 incrementally using real upstream examples and independent geometry checks.

## 3. Verification specification

All three examples must produce exactly one closed body, with two native model callbacks, matching the CBPF result identity and independent SolidCraft inspection. Expected geometry in mm and mm³:

| Source (pinned upstream) | Volume | Minimum XYZ | Maximum XYZ |
| --- | ---: | --- | --- |
| examples/cut/model.py | 22000 | (-30,-20,-5) | (30,20,5) |
| examples/join/model.py | 3700 | (-10,-10,-2.5) | (10,10,10.5) |
| examples/intersect/model.py | 2000 | (-10,-5,-5) | (10,5,5) |

The cut removes 20×10×10 from 60×40×10. Join combines the two touching boxes of 500 and 3200 mm³. Intersect retains 20×10×10. Use existing primitive tolerance floors (1e-5 volume, 1e-6 bounds; relative 1e-6). Require exact agreement between product and independent measurements. Verify source bytes, earlier CAD geometry and original document revision unchanged; one new active unsaved tab. Preserve all earlier report cases and add separate CAD cases for the new examples.

Independent Rust tests cover all allowed operations and forbidden command/target shapes, including a Boolean as the first callback. Use actual frozen CBPF with the upstream connector fixtures to check both callbacks, including the target identity returned by the first response. Run actual SolidCraft verification on Linux and Windows using the existing relocated binary fixture. Keep I029 and previous checks. The permanent I029 DEV result must pass before integrating this slice.

## 4. Status

Historically implemented and qualified on both platforms. On 10 December 2026 the maintainer rejected the operation-by-operation Remote dispatch. [I030r](0030r-generic-execution.md) supersedes that implementation. Retain the existing regression evidence; do not extend the historical dispatch.
