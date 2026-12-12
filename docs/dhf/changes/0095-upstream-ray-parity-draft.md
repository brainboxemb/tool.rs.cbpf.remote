# Upstream report draft — SolidCraft 0.62.0 world-ray results differ between CLI and desktop

This is a draft for review in Remote issue #253 and CBPF issue brainboxemb/lib.py.cad.cbpf#963, not an upstream submission.

## Reproduction without CBPF

Use SolidCraft 0.62.0 released CLI and desktop. The same two commands are in [ray-parity.json](../../../modules/verification/fixtures/ray-parity.json). In a fresh CLI session, run:

```text
solidcraft-cli run ray-parity.json --quiet --results --json-out result.json
```

In a fresh running desktop, send the same commands through authenticated `engine.execute`. Use the document ID explicitly. Then create/open another tab and repeat only the original document's `view.pick` request, without activating it. The original body is a 5 × 6 × 7 mm box at [0,0,0], named Body1.

Linux evidence: actual released binaries, Remote diagnostic CI [49015718615](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/49015718615), [failed-checks artifact 16634442412](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/49015718615/artifacts/16634442412). The headless script passed and the direct desktop requests completed independently of CBPF.

| Observation | CLI | Active desktop |
| --- | --- | --- |
| Frame | rays | window |
| Face interior [2.5,3,7] | Body1, face 0 | Body1, face 0 |
| Edge [0,3,7] | edge.index = 0 | edge absent |
| Vertex [0,0,7] | vertex.index = 1 | vertex absent |
| Miss | null | null |

The original document was explicitly addressed as a background tab later in the same fixture: `view.pick` was refused, while independent measurement still worked and the active tab and original geometry were unchanged. The source script and original box remain unchanged. Both Linux and Windows independently reproduced the same minimal discrepancy in retry [49016308776](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/49016308776). Inspect [Linux artifact 16634752233](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/49016308776/artifacts/16634752233) and [Windows artifact 16634454424](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/49016308776/artifacts/16634454424): `ray-headless.json`, `ray-desktop-active.json`, `ray-desktop-background.json`, `ray-parity.json` and `bracket-desktop.json`. Both report active/background parity false, preserved documents and the same partial Bracket volume. The first Windows minimal check stopped before execution because the candidate had an incorrectly copied CLI checksum; the retry used the exact published digest with no bypass. Both Secure Engine jobs passed; the Standard control task remains red.

## Expected

For body-only world rays, return the same exact geometry observations and warnings as the CLI: body/face, edge/vertex where applicable, hit point, normal, depth and null misses. The request should work against its explicit document independent of the visible tab, without switching tabs or mutating the model. Pixel and viewport-specific queries should retain their existing semantics. If changing the existing command would break a documented viewport behavior, provide an explicit exact world-ray command or mode with a documented common contract.

## Relevant implementation

- [Engine command](https://github.com/tangency-labs/solidcraft/blob/v0.62.0/crates/engine/src/cmd/view_pick.rs#L21-L35) documents `frame: rays`, exact geometry and the same answer headless as with the app.
- [Engine result](https://github.com/tangency-labs/solidcraft/blob/v0.62.0/crates/engine/src/cmd/view_pick.rs#L106-L144) uses kernel ray casting, warning retention, and exact edge/vertex indices.
- [Desktop intercept](https://github.com/tangency-labs/solidcraft/blob/v0.62.0/crates/ui-egui/src/control.rs#L302-L308) answers all `view.pick` requests using the viewport. The viewport source explicitly omits edges and vertices when the ray has no pixel. [Background dispatch](https://github.com/tangency-labs/solidcraft/blob/v0.62.0/crates/ui-egui/src/control.rs#L2673-L2679) refuses `view.pick`.
- Related original parity request: tangency-labs/solidcraft#16240 (closed).

## Consumer impact

The CBPF absolute Hole entry guard uses observed receiver planes, exact hit points, unique face identity and boundary information. It must not infer that a missing edge or vertex means a face interior when the viewport never supplies those fields. Actual catalog Bracket fails on both 0.61.0 and 0.62.0 desktops on Windows and Linux; it leaves one closed body at 22988.49555921539 mm³ rather than 22385.309769726144 mm³ (two missing Ø8 through holes). Earlier documents are preserved. Do not solve this by changing CBPF acceptance, relabeling the frame, or retrying a partial write.

A regression should also cover a ray-casting failure on a body, warnings retained, body filters, transformed occurrences, active/background target identity, and existing pixel picks. The current minimal box proves topology and document parity independently of CBPF, not every warning case.
