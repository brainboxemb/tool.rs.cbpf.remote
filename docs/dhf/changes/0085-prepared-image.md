# I085 — Refresh prepared standard build image after I059 (#229)

## Goal

Restore the prepared Linux build after the locked control dependency changed in I059. Keep the standard product build independent of the WASM engine.

## Change

Adopt only the candidate image digest and exact build input blob map from the successful separate DEV image workflow [48974395104](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48974395104), artifact 16616659599. Review all ten input identities against the current DEV tree. Do not edit the recipe, lockfile, compiler flags, dependency cache, task resolver or product source.

The current candidate verification measured 8.908 s offline build, 21.254 s tests and 0.003 s CLI check, 504 fresh artifacts and only the three existing workspace packages rebuilt. These are observations, not a new performance target.

## Acceptance

- Exact input map and digest agree with the immutable candidate; stale inputs still fall back to the existing runner.
- Focused Linux build/test selects this image, executes without network access, and uploads the exact verified standard executable and check evidence.
- No Wasmtime in the standard dependency graph, no guest build, and no new secure-engine requirement.
- Preserve current DEV verification policy and record its actual result. No product release or performance regression claim from the pin change alone.
