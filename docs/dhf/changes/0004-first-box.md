# I004 — First CAD model (#11)

## Goal

Prove that Remote can create geometry in a running SolidCraft desktop without changing existing documents.

## Command

`cbpf-remote --solidcraft-box PORT TOKEN_FILE`

Use the authenticated TCP connection from I003. No new dependencies.

## Execution

| Step | SolidCraft command | Expected result | Timeout |
| --- | --- | --- | --- |
| 1 | document.list | List existing document IDs | 2 s |
| 2 | file.new (name: CBPF Box, new_tab: true) | Return a new document ID | 10 s |
| 3 | inspect.measure | body_count = 0, bodies = [] | 2 s |
| 4 | solid.box (length: 20, width: 30, height: 40) | Create the box in the new tab | 10 s |
| 5 | inspect.measure | One closed body; expected bounds and volume | 2 s |
| 6 | document.activate (document_id: new ID) | Activate the new tab | 10 s |
| 7 | document.list | New tab active and unsaved; existing IDs retained | 2 s |

Steps 3–5 target the new document explicitly. Example request for step 4, after authentication:

```json
{
  "id": 4,
  "method": "engine.execute",
  "params": {
    "command": "solid.box",
    "params": {"length": 20, "width": 30, "height": 40},
    "document": "new-tab"
  }
}
```

The document field is in the outer params object, not the command's geometry parameters. Each message is newline-terminated JSON. The first request carries the token; later requests reuse the authenticated socket.

## Output and failure

Success: exit 0; one JSON object on stdout with document_id, measurement, connect_ms, new_ms, blank_ms, box_ms, measure_ms and total_ms.

Failure: non-zero exit and an error on stderr. Stop at the first failure. Do not retry a write, roll back or close the tab. A partial new tab can remain. A timed-out write may already have taken effect. Connect timeout is 2 s; per-command timeouts are listed above.

Current limitation: the error does not consistently identify the failed step or new tab ID. Add this diagnostic before using the command as a general model execution interface; see [issue #15](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/15). Do not claim that I004 implements it.

## Acceptance

| Check | Method | Expected |
| --- | --- | --- |
| New document | Real desktop, independent Python client | One new active unsaved tab; existing tabs retained |
| Geometry | Independent inspect.measure | One closed body; bounds [0,0,0]–[20,30,40] mm; volume 24000 mm³ |
| Preserve existing work | Seed original tab with a 5 × 6 × 7 mm box; compare geometry and revision before and after | Original geometry and revision unchanged |
| Unknown target | Python reference client sends a write to a nonexistent document ID | Request refused; both tabs unchanged |
| Wire request and failed write | Rust unit test with a mock TCP server | Exact targeted request; one send, then socket closes on refusal |
| Regression | Existing I003 desktop and socket tests | Pass |

Geometry tolerances: ±0.001 mm per bound coordinate and ±0.001 mm³ for volume. Run the real desktop checks on Linux and Windows using the existing control fixture. No second desktop startup.

Record build and command times in the DHF report; no performance limit is part of I004 acceptance.

## Out of scope

Saving, general modeling API, concurrent editing, automatic rollback, Python modeling, WASM and CLI bridging.

## Review note

This clarification was written after I004 implementation and qualification. It records the actual command contract and the diagnostic gap; it does not retroactively change the acceptance results. Source: SolidCraft 0.57.0 control protocol, PR #12 and its real desktop checks.
