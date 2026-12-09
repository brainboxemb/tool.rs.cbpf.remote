# I012 — Minimal model editor and first maintainer test (#28)

## Goal

Provide a Windows development build in which the maintainer can connect to SolidCraft, edit a simple CBPF model and run it. The first manual test must not depend on the parameter panel, general project imports, Assistant or release packaging.

Prerequisite: I011 must pass its real CAD acceptance on Linux and Windows before merging this change. Editor state/file handling is independent and can be prepared while I011 CI runs. No dependent integration or merge until I011 is accepted.

## User workflow

1. Unzip the Windows test package and launch CBPF Remote.
2. Start SolidCraft 0.57.0 with its control endpoint and connect using port and token-file path.
3. Edit the initial source or open one UTF-8 model file:

```python
from cbpf import Box

model = Box(20, 30, 40, name="TestBox")
```

4. Select Run. The first run may initialize the Runtime; the window remains responsive. The new unsaved CAD document contains one centered box, volume 24000 mm³. Existing documents remain unchanged.
5. Change length to 25 and run again. A separate unsaved document contains a 30000 mm³ box. The existing model and first result remain unchanged.
6. Save the Python source to an explicitly chosen file, if desired. Saving source does not save the CAD model.

## Editor

Use the existing egui multiline monospace text control. One source buffer, no tabs or new editor dependency. New/Open/Save use an explicitly entered file path. Display the current path, unsaved/dirty state and a bounded status area. Confirm discard before replacing modified text, and confirm overwrite when saving to another existing file or when the opened file has changed on disk. A failed operation leaves the current source and saved baseline intact.

The editor model is independent of egui: current source, saved baseline, optional path. Use the Runtime's existing 64 KiB source limit, regular UTF-8 files only, no automatic directory creation. Preserve bytes as authored, including line endings; invalid UTF-8 or an over-limit file is refused. Save via a temporary file in the same directory and replace only after a successful write. This is a trusted local file operation, not a filesystem permission mechanism. No guest receives a host file path.

## Execution

The GUI snapshots the current source on Run and submits the existing connection owner's model command. No socket or interpreter work in a frame. Use the packaged, exact verified ABI 4 guest at runtime/ next to the executable; no automatic download. The persistent model thread loads it once, and reuses the compiled Runtime. Display running/completed/error status (first run initializes the module). The existing connection owner reserves each run; refuse concurrent actions. No automatic retry or rollback.

Extend I011's exact Box policy, not the command interface:

| Request | Allowed |
| --- | --- |
| solid.box | operation new; finite numeric length/width/height in (0, 100000] mm; centered corner equal to negative half-dimensions; one nonempty name of at most 64 ASCII letters, digits, underscores, hyphens or spaces |
| inspect.measure | Exactly once after the box, empty parameters |
| All other | Refuse before transport |

Accept exactly the six Box parameters above, no document ID or targets. The CAD owner creates a new tab only after the first valid callback. It records dimensions/name/corner from the accepted request, passes the approved parameters unchanged, attaches the host-owned document ID, and validates measured bounds, closed body and volume against that request (0.001 mm and 0.001 mm³). Reject source with unsupported commands; no attempt to support all CBPF features. A late failure may leave a partial tab; identify the step and known document ID. Clear stale results on new execution. No arbitrary host file access, process launch, saving CAD documents or sandbox-complete claim.

## Acceptance

| Check | Expected |
| --- | --- |
| Editor state and file I/O | New/open/save, exact UTF-8 bytes, dirty/discard/overwrite, invalid/oversize file and write failure preserve buffer |
| Runtime callback policy | Two distinct source snapshots produce 20 and 25 mm lengths; no stale input, target injection or unauthorized operation; refusal/recovery |
| Worker/GUI | No duplicate run, no GUI-thread CAD/interpreter execution, failure and measured result visible |
| Actual CAD | Independent measurement of 24000 and 30000 mm³ centered bodies, new active unsaved tabs, earlier geometry and original revision unchanged |
| Test package | Windows executable built with model profile, exact verified guest and manifest, example model.py, README and SHA-256 inventory; actual artifact downloadable |
| Manual checkpoint | Maintainer tests the application; do not begin I013 until this feedback is available |

Develop using Linux and stubs first. The final Windows artifact and both-platform real CAD acceptance are explicit. Do not equate window smoke or worker CLI verification with a successful manual GUI click.

## Out of scope

General CAD command authorization, project/module imports, parameter UI, multi-file editor, Assistant, sandbox permission design, installer, production release.
