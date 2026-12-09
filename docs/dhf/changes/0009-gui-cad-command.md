# I009 — First CAD command from GUI (#20)

## Goal

Create and verify the existing 20 × 30 × 40 mm test box from a connected Remote window without moving protocol or modeling work into the GUI thread or changing the user's existing documents. Resolve the diagnostic follow-up #15.

## Command and result

Add CreateBox to the I007 worker command contract. The GUI enables Create test box only in Connected; submission enters Modeling. One outstanding request, no additional command until its result. The worker uses its authenticated socket and the existing I004 sequence. On success return a typed result with document ID, measured dimensions/volume and existing timing fields; display the result and clear the stale read snapshot. Check can refresh document state. On failure report a typed error and drop the connection; reconnect must be explicit.

| Step | Wire command | Target and expected result |
| --- | --- | --- |
| 1 | document.list | Existing document IDs |
| 2 | file.new | A new ID |
| 3 | inspect.measure | New ID; no bodies |
| 4 | solid.box | New ID; length 20, width 30, height 40 |
| 5 | inspect.measure | New ID; one closed body; expected bounds and volume |
| 6 | document.activate | New ID in command params |
| 7 | document.list | New active unsaved tab; old IDs retained |

Keep I004 targeting and geometry tolerances. The GUI has no wire JSON or socket access. Route --solidcraft-box PORT TOKEN_FILE through the same worker's Connect, CreateBox and Disconnect commands; preserve its JSON output fields. Box-sequence timing remains separate from connection verification and process startup.

## Error contract

A box failure contains the failed step, known new document ID (or unknown), safe reason and disposition:

| Disposition | Meaning |
| --- | --- |
| NotSent | The request was not transmitted or shutdown was observed before the step |
| Refused | A valid matching SolidCraft error reply was received; no rollback guarantee |
| WriteOutcomeUnknown | A write might have reached SolidCraft but its valid reply was not received |
| ReadFailed | A read/transport failure; previous writes may already have succeeded |
| VerificationFailed | Returned data or geometry did not meet I004 acceptance |

An invalid new-document ID after file.new cannot identify the potentially created tab; report unknown ID and uncertain creation outcome. For each write distinguish explicit refusal from loss/timeout/invalid reply. Do not retry a write, roll back or automatically close a tab. On failure a partial new tab can remain.

Preserve a sanitized SolidCraft refusal reason; authentication failures remain generic. Redact the launch token (including case variants), remove control characters and cap displayed text. Do not log raw requests/replies or the token. Preserve existing read-only io::Error behavior where possible; use a structured internal transport error for the CAD operation.

## Threading and shutdown

No changes to GUI/worker ownership. The worker serializes all requests and observes shutdown between I004 exchanges; it cannot cancel an in-flight write. Existing 2 s read and 10 s model deadlines stay unchanged. Closing the window requests stop and joins outside the event loop; partial new work can remain. No automatic reconnect.

## Development verification

Develop and run the existing TCP stub tests on Linux first. Once the command and error contract pass, explicitly select the real SolidCraft control check for the acceptance PR. Use Windows when cross-platform behavior needs confirmation; for this first worker CAD-write integration, verify both platforms once before merge. DEV runs the normal path-based minimum. Stub results do not replace independent geometry evidence.

## Acceptance

| Check | Method | Expected |
| --- | --- | --- |
| GUI action | View/client tests and existing window smoke | Enabled only Connected; nonblocking submission; typed result/error; pending rejects duplicate |
| Wire sequence | Mock TCP server | Exact I004 targeting; one send per operation; authenticated socket reused |
| Error details | Mock explicit refusal, invalid reply, lost reply/timeout | Step, known/unknown ID, sanitized reason, correct uncertainty; no retry |
| Shutdown | Mock holds reply then releases after stop | No subsequent command transmitted |
| Real desktop | Existing independent fixture, Linux and Windows | Seeded original 210 mm³ geometry and revision preserved; one new active unsaved closed 24000 mm³ body, bounds [0,0,0]–[20,30,40] mm; unknown target refused |
| Regression | Existing I003/I004/I007 checks | Pass; no new dependencies |

Tolerances: ±0.001 mm per bound coordinate; ±0.001 mm³ volume. No new desktop startup. Actual manual GUI-to-desktop testing is separate from the automated worker and GUI checks.

## Out of scope

General CAD dispatcher, arbitrary geometry parameters, Python, CBPF, automatic rollback, saved configuration, heartbeat, async runtime, release packaging.
