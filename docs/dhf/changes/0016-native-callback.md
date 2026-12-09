# I016 — Real CBPF native command boundary (#42)

## Goal

Run the qualified absolute_box model through the actual CBPF SolidCraft backend and observe its native request in Rust. Then replace only the synthetic command handler with the existing authenticated SolidCraft transport. No alternate modeling API, legacy Runtime, or interpreter distribution.

## I016a: callback proof

The trusted test Python process receives source and a callback, using stdin/stdout UTF-8 JSON lines and separate bounded stderr. The public Rust entry point is run_callback_fixture; the caller owns the synchronous command handler and receives the remaining deadline. Reuse the existing fresh-child lifecycle and bounded diagnostic functions. The Python wrapper invokes the real EmbeddedConnector callback, not a copied CBPF translation. It returns an actual native JSON object to that connector; Rust does not fabricate a CBPF Design.

Request frame: {"kind":"call","id":1,"command":"native.name","params":{}}. IDs strictly increase from one. Response: {"id":1,"ok":true,"result":{}}. Final frame: {"kind":"result","value":{}}. All frames must be one object and end in LF. Any protocol error or rejected handler aborts the run; no retry or next command. The first implementation permits up to eight callbacks per fixture, 4096 bytes per frame, 36864 bytes total stdout framing, 4096 bytes stderr, and 4096 source bytes. Result is accepted only after clean child exit and EOF. Cancellation/deadline stops and reaps the direct child; the synchronous handler must return within its supplied remaining budget, since Rust cannot interrupt arbitrary blocking callbacks. This is not a sandbox and does not control descendants. No direct CAD access in the execution crate.

Acceptance: ordinary callback tests cover request identity, exact framing, response validity, failure/no retry, output limits, timeout and fresh recovery; actual S125 absolute_box through Forge.execute produces exactly the upstream native solid.box request (including placement and body name), returns the upstream fixture response, and reports the observed FixtureBody. Verify exact numeric values independent of JSON integer/float encodings. Also reject that actual native request with no successful Design and recover. Run both operating systems using existing cbpf-source task.

## I016b: actual CAD

After callback proof, use a handler owned by the connection worker or equivalent single owner. Create a fresh explicit target document outside the model; preserve original document. Use existing transport to forward actual native command/params to that document; no hardcoded box command in execution. Verify independent measurement: bbox [-30,-20,20] to [30,20,30], 24000 mm³, one closed body, original document unchanged. Only the fixture verifier knows the expected geometry. Start with trusted local models; no security acceptance.

## Performance

Measure the actual model load, execute and command round trip, total end-to-end time and incremental development checks. Do not optimize rare cold builds ahead of this milestone.
