# I019b — Ordinary prepared Linux CI (#52)

## Goal

Use a previously qualified dependency image for ordinary application builds, without constructing it during application CI or acquiring SolidCraft. Preserve standard Cargo, existing task functions, evidence and native Windows acceptance.

## Selection

The image is identified by immutable GHCR digest and exact Git blob IDs of its recipe, Docker context exclusions, Cargo workspace manifests, lockfile and any Cargo/toolchain/build-script inputs. A missing/stale pin uses native fallback; malformed pin fails validation. The planner records the reason and binds the selected digest into the runner plan. Only Linux scopes containing build and no cbpf-source, gui, control or performance task use the image. Small standalone tests, tooling-only checks and desktop qualification remain native. Stable/manual full verification remains native on both OS. No ordinary application build publishes or reconstructs an image.

## Execution

Use the existing CI runner inside the prepared image, with the checkout mounted at /work, offline Cargo and no external network. The existing runner recomputes event scope, validates the bound plan and checks actual build/test output. CARGO_TARGET_DIR is respected by the build and verification modules. Copy the produced executable into the normal evidence/artifact path when build succeeds; no synthetic binary. The workflow retains one plan and the same platform build job; only the environment differs. The image contains dependencies and compiler, not changing product source. No cache framework.

## Acceptance

- Unit tests prove exact input match, fallback on any manifest/recipe mismatch or absent pin, no prepared path for unrelated standalone or CAD/GUI/release scope, and binding consistency.
- Qualify changed workflow and all existing real native desktop regressions on both OS.
- On a separate ordinary application edit, actual fresh runner pulls pinned image, invokes existing CI module, and passes build/test and CLI. Measure image transfer, container startup/command, build/test and total workflow, and prove no external recompilation. No SolidCraft download or launch.
- Image publication remains a separately selected environment-maintenance activity; no unqualified digest accepted. Compact profile is CI-only if selected; native debug and release checks unchanged.

I019 experimental runs 48332131429 and 48333778656 established dependency reuse. The latter pulled 16.18 s; build+test 5.166 s, entire container invocation 18.86 s. The <10 s Cargo build/test objective is demonstrated, not the total hosted workflow objective. I019a (#51) removes internal project wheel setup and narrows scope; its DEV run must pass before integrating this change.

## Selected image

Compact image experiment 48334807853 passed on an independent runner. Digest ghcr.io/brainboxemb/cbpf-remote-build@sha256:8be528ba755dd31f7aed6437f6cd19b90fae7448c6e091e1867558aa2e6d4a5d; size 692571241 bytes, build 123.85 s, push 10.59 s, fresh pull 10.72 s, full container invocation 12.19 s. Actual Cargo build 1.008 s plus test 2.961 s = 3.969 s, 167 fresh artifacts and three local crates rebuilt. All 46 tooling and 30 application tests passed offline. Executable size 51105288 bytes. This image uses debug assertions but no debugger symbols, explicitly scoped to ordinary Linux CI. Native debug and full verification unchanged. The checked-in pin records exact input blobs from the qualified image experiment. Build times are not total hosted feedback times.

## First ordinary-scope probe

Temporary PR #54, run 48336144240, correctly selected build,test only, but the prepared-image input identity was incomplete: rust-toolchain.toml was missing from the checked-in pin. The resolver safely chose native fallback. The actual compact-image experiment and current tree have the same toolchain blob 0b8307a21c93e4335499c49321071e6c9353150e (Rust 1.99.1, minimal); the published image uses that exact Rust version. Add the missing input identity, not a bypass, and repeat the ordinary-scope proof.
