# I090 — Share the CAD callback owner between execution engines (#245)

## Goal

Keep one application-owned CAD connection and one stage lifecycle when the isolated evaluator is integrated. Extract the current callback body into a small owned CadRun object; do not introduce a second application Run or Apply implementation.

## Change

The connection worker retains its Option<Connection>. For model evaluation only, move the existing connection into CadRun, together with the optional stage, creation-attempt flag, callback count and duration. Its dispatch method retains existing cancellation, policy, budget and scoped transport checks. The ordinary evaluator calls this same method synchronously. Recover the connection and stage observation before reporting evaluator success or error. The worker's existing error/disconnect policy remains. No connection clone, new socket, model-specific translation, new dependency or changed permission. The future isolated evaluator can own this state for the lifetime of its Store rather than requiring an unsafe borrowed reference.

## Acceptance

- TCP stub verifies two model callbacks and later inspection use the same connection and increasing request IDs. Verify exact scope and unchanged response, one stage per run, no stage creation after denial/cancellation, recovery of the original connection on refusal.
- Existing ordinary product and actual Run/Apply cases pass on Linux and Windows. No changes to deadlines, source admission, publication policy or runtime variant. The isolated feature and its own product test remain separate later work.
