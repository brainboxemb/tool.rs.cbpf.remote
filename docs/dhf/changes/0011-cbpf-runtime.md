# I011 — CBPF integration through the shared Runtime (#26)

## Goal

Generate a fixed CBPF Box through the shared Runtime, first with a synthetic CAD handler and then with a real SolidCraft document. Keep the existing Remote build fast and the GUI independent of execution and CAD communication.

## Part A — Direct consumer

Use the immutable Runtime revision and ABI 4 guest identified in I010: Runtime `dbab968bc8585b8cf6a42dfb6933fabbd8b1f797`, CBPF S117 `ff4778db8c7898c5bb766b2ff242d473e50cf3be`. S117 is the qualified snapshot in that pair, not a claim that it is the latest CBPF revision. The Linux guest from upstream run 47893073998 has SHA-256 `a694f9761feb34eb4ff33b3d8ea3e6b6f28b4eef450ce6e9b3763304b35a9151`; use the matching manifest and host revision, never relabel an artifact. Verify the Windows pair separately when required.

The upstream Cargo package is `forge-wasmtime-probe`, with feature `execution` (not `staged-abi`, `qualification` or the embedded interpreter). Use a normal optional Git/rev Cargo dependency under an opt-in model-runtime feature. Default builds must not compile Wasmtime or Cranelift. Preserve one workspace and one reviewed Cargo.lock. Compare every existing and newly resolved package identity with the prior Remote and upstream locks; report changes before compiling the new feature. Do not copy upstream source or hand-write dependency resolution.

The available local environment has no Cargo and cannot resolve github.com. For the one-time lock candidate only, use a temporary Rust test on this draft branch: copy the current manifest and lock to an isolated temporary directory, add the proposed optional dependency, run standard `cargo update --workspace --manifest-path <temporary Cargo.toml>`, retain the candidate lock in the CI log and compare it with both existing locks. Remove this temporary fixture after collecting the lock. It is not a permanent test or a new CI task. Do not modify the ordinary workflow or permanent build configuration merely to generate the lock. All later builds use --locked.

First candidate [48258634019](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48258634019) fetched the exact Git dependency but failed resolution: Remote's existing lock selects getrandom 0.4.4 (ahash and jobserver); Runtime requires exactly 0.4.3. Test an explicit Cargo update -p getrandom@0.4.4 --precise 0.4.3 in the same isolated candidate. This is a proposed shared-package change, not an accepted downgrade. Review all affected identities and prove both-platform regression before integrating a changed product lock. Do not change the qualified upstream revision or hand-edit the lock.

Second candidate [48259047094](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48259047094) resolved 365 packages. Relative to the existing 293-package lock it removes getrandom 0.4.4 and r-efi 7.2.0, adds 74 identities, and retains all other existing identities. Five newly added Cranelift packages resolved to 0.135.11 rather than the upstream qualified 0.135.10; request the upstream versions explicitly using Cargo update --precise. Existing shared versions (cc, find-msvc-tools, memchr, pin-project-lite, rustc-hash and zlib-rs among others) are not silently replaced; their compatibility requires a consumer check. The temporary fixture also compiles an actual fixed public Runtime consumer in an isolated target to measure link cost without changing the product lock. It does not fetch or run a guest in this compile check. The actual guest execution remains required before Part A is complete.

Third candidate [48260084055](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48260084055) passed the isolated consumer compile/check (81.134 s build; 218196336-byte debug executable; 2.458 ms process check, not Runtime load). All 13 Cranelift packages now match 0.135.10. Verified artifact 16262711986 contains the generated candidate manifest and lock (lock SHA-256 506465ade74fd9d1ddb65d9ca93e57ec0480cdd48eda59aa14a1e911c1efca50). The temporary resolution test is removed after collecting this evidence. Product Cargo.toml and Cargo.lock are unchanged. Retain the fixed consumer fixture for the actual guest experiment. The verified upstream ABI 4 guest is available in the downloaded evidence, but an authenticated transfer into the consumer runner is not configured. Alternatively use the exact upstream checkout and its existing source preparation/guest build entry points; record the actual resulting guest identity rather than assuming byte identity. Do not repeat the dependency resolution as an ordinary test. No guest execution has occurred yet.

The actual consumer experiment uses a single fixed source:

```python
from cbpf import Box

model = Box(20, 30, 40, name="FixtureBody")
```

Use the Runtime's public `Runtime::load` and `Runtime::run` on an execution thread with the upstream qualified 32 MiB stack. Load one exact guest and reuse the compiled Runtime; each run uses a fresh bounded store. The synthetic handler accepts only the expected Box creation and measurement requests, returns fixture responses, and refuses all other commands. Verify the exact named command sequence, dimensions, reported volume and denial/recovery; no geometry claim. Record preparation time, first and repeated run time, callback counts, build time and executable size. Use a single opt-in example or test, no GUI and no SolidCraft. The guest is an explicit verified input. Prefer reusing an existing trusted artifact or upstream pinned guest build; no copy of its build pipeline and no secret in the repository. Resolve how hosted CI obtains the exact pair before claiming hosted acceptance.

## Part B — Real CAD

Only after Part A is green, add a small consumer adapter to the existing connection owner. The execution thread owns Runtime, not the socket. The CAD worker reserves one run and new document for the fixed source, receives at most one bounded callback at a time, verifies the run/document identity and uses the smaller of the remaining Runtime deadline and the CAD command deadline. The GUI is not involved in callbacks. Reject concurrent ordinary CAD commands until the reservation ends. Do not let guest parameters select an existing document, save files, or activate arbitrary tabs. Verify the independent original geometry/revision and new 20 × 30 × 40 mm closed body; volume 24000 mm³. Scope and expected bounds must be derived from the exact CBPF source and actual SolidCraft behavior, not copied from the raw I004 coordinate convention. On failure stop, report the first cause and uncertain writes; do not retry or automatically publish a partial model. No automatic rollback or arbitrary script execution in this step.

## Acceptance

| Check | Expected |
| --- | --- |
| Ordinary Linux build/test | Existing tests pass; no Runtime engine, guest download, GUI or SolidCraft for ordinary source-only checks |
| Dependency resolution | Exact Git revision, reviewed single lock, no unrelated identity updates silently accepted |
| Opt-in consumer | Exact ABI 4 pair loaded, fixed Box command and measurement delivered in order, refusal and fresh recovery; actual measurements recorded |
| Real desktop | Independent measurement of new closed 24000 mm³ body and preserved original; no existing-document writes |
| Platform | Linux first; Windows only for actual consumer integration acceptance |

No release, general model runner, editor, new sandbox permission, guest distribution system or arbitrary host-command API. If the exact dependency/guest cannot be obtained, record the blocker instead of substituting an unqualified pair.

## First user test checkpoint

Maintainer request 2026-12-09 08:34:19 UTC: provide a test build as soon as the editor can run a simple model. Complete I011's real CAD path first, then I012's minimal editable model and Run action. Package a Windows development binary and the exact verified guest with a small example and instructions. Do not wait for parameters, Assistant or release packaging. This is a manual acceptance checkpoint, not a production release.

## Guest acquisition experiment

Both Runtime and Remote repositories are public. Try the official GitHub Actions artifact endpoint for the exact upstream artifact with the runner's ordinary read-only token; do not request new secrets or expose a token in logs. Verify the archive and guest against the previously recorded hashes before execution. If access is refused or the artifact expires, the supported alternative is the pinned Runtime checkout's existing source preparation and unified guest build, followed by its qualification when the bytes differ. Do not substitute an arbitrary guest, add binary blobs to Git, or implement another guest builder.

## Consumer build and test scope

Use the already generated candidate manifest and lock in the draft PR, with the Runtime dependency optional. The candidate is not accepted or merged until actual guest execution and ordinary regression checks pass. Move the fixed consumer into a feature-gated Cargo example, not a second application workspace. Add one explicit runtime verification task to the existing CI entrypoint. This task compiles the example, obtains and verifies the guest, executes the synthetic fixture and records timings. The ordinary build and tests must not compile the engine or download a guest. Stable/full checks include the runtime task. A temporary branch can explicitly request it; Runtime adapter and example changes require it on Linux. For the initial change to the shared lock and CI infrastructure, retain the already agreed both-platform regression scope. Real SolidCraft remains a separate acceptance step.

The guest is a verified input, not a dependency downloaded by the application. First try the exact upstream archive through the official GitHub API using the ordinary runner token. Do not follow a cross-origin redirect with an authorization header. If access or retention prevents this, obtain it from the pinned upstream source preparation and guest qualification, using the upstream modules rather than duplicating their implementation. Compare the rebuilt manifest and module digest; different bytes require upstream qualification on those exact bytes before the consumer uses them. Save the verified guest and manifest in the explicit runtime test artifact so the later Windows editor test can reuse them. Local execution can use CBPF_RUNTIME_GUEST_DIR pointing to the exact previously qualified guest. No changes to the default application execution path in Part A.
