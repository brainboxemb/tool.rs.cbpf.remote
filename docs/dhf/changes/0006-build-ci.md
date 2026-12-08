# I006 — Implement build and CI architecture (#16)

## Goal

Run the required build and test tasks locally and in CI without repeated benchmarks or unrelated desktop checks. Keep DEV verification independent of work on the next PR.

## Design

Implement [I005 architecture](../../architecture/build-ci.md). Keep one Python build module, one Cargo workspace and the existing desktop fixtures. Root ci.yml owns permanent policy; matching build.yml adds work on a temporary branch. Use changed paths from the exact event commits; fail safe if unavailable. Local explicit selection is for development only. No product Rust changes.

## Acceptance

- Local and hosted execution use the same task functions. Build runs once; performance is explicit.
- Documentation-only events do not build or download a desktop, and cannot cancel product CI. Selection-only changes validate the resolver. Unknown impact selects safe full product scope.
- GUI, CAD, shared source, mixed paths, invalid/stale selections, DEV and main policy are covered by resolver tests.
- Failed build blocks dependent tasks; independent evidence is retained. Failed benchmark restores source.
- Hosted Linux and Windows pass required implementation checks. Demonstrate a documentation-only run separately; report actual selected tasks and timing.
- Record PR and DEV evidence independently. Start the next branch after merge without waiting for DEV.

## Out of scope

Product UI, transport implementation, dependencies and caching. I007 will separate GUI configuration/triggering from a worker-owned SolidCraft connection; design its lifecycle and threading before implementation.
