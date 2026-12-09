# I012a — Efficient application builds and clear reports (#30)

## Goal

Reduce development feedback time without changing product behavior. Preserve the verified I012 Windows package and manual acceptance checkpoint (#28). No I013 work.

## Baseline

I012 final acceptance 48270659695 compiled the application twice: 235.277 s Linux and 377.048 s Windows (sum of build commands, not job wall time). No hosted Cargo target cache. I012 focused run 48267621948 has a different scope from I011 full acceptance; see the dated review correction. The Runtime must remain reusable between model runs.

## Design

1. Select the application configuration before executing any build. When runtime is selected, build the executable and reference example in one Cargo invocation, run the matching Rust tests, and use that executable for CLI, GUI, CAD, packaging and performance. The runtime task verifies the already built consumer; it does not compile another application. Feature-off tests remain available in separate explicit build/test runs. Retain all existing integration tests; do not silently drop them.
2. Adopt one workspace with apps/remote and crates/{control,model-execution,core,ui}. Keep one lock and target directory. Control owns protocol and socket; model-execution owns the Forge Runtime and a neutral callback interface; core owns coordination, CAD authorization and worker lifecycle; UI depends on core and owns editor state. The thin application depends on UI/core. No GUI in control/model-execution and no Forge Runtime types in control. Start with meaningful boundaries, not one crate per file. Use Cargo metadata to verify dependency direction and determine affected package tests. Changes to shared contracts rebuild consumers; GUI-only edits must reuse unchanged control and execution libraries with a matching cache.
3. Compare the current optimized profile to a dev profile with reduced debug information and package-level dependency optimization, as in SolidCraft v0.57.0. Measure build, link and Runtime initialization before selecting a permanent profile. Do not copy upstream infrastructure. Use standard Swatinem/rust-cache with explicit configuration keys and success-only saving; report restoration, saving and actual reuse across runs. Keep no custom cache or workspace lock.
4. Keep focused checks on Linux and stub CAD. Explicitly select actual desktop/Windows only when required. For this migration retain a final both-platform check of all changed paths; do not re-run the full acceptance merely for a report edit.
5. Apply the nine-point I012-01 review through a dated correction, fixed table index, corrected Windows instructions, targeted file/package tests and consistent concise report guidance. Preserve historical reports. Reports alone must not trigger product builds.

## Implementation and verification order

First eliminate duplicate builds with the existing profile, keeping architecture and flags unchanged to isolate the effect. Test the build selection, same executable reuse and dependency policy. Then extract crates, test their dependency boundaries and independent control tests. Measure profile variants separately; introduce standard cache and demonstrate cold and restored-cache runs with one small GUI edit. Record actual rebuilt crate names and total wall time. Use the existing module-based CI entrypoint; no new controller.

## Proposed targets (not achieved results)

| Measurement | Target |
| --- | --- |
| Application compile commands per selected build | 1 |
| Cold Runtime-enabled Linux compile, same scope/profile | Below previous combined 235.277 s; measure actual |
| Warm unchanged application build | <= 5 s |
| Warm GUI-only source edit, including relink | <= 15 s Linux; no control or execution recompilation |
| Focused cached Linux build/test job | <= 60 s excluding queue; report cache overhead |
| Runtime initialization | No material regression against I012; measure comparable samples |

Targets are provisional engineering goals, not a basis for suppressing failed evidence. Measure repeated samples and report limitations. Explicit model verification may add guest preparation and execution time; do not confuse this with compile time.

## Integration

Separate branch based on qualified I012 head 5294f99 while manual acceptance is pending. Do not merge correction before I012 integration. Preserve artifact 16267198017 and exact package hash. No release or manual acceptance claim. If a target is missed, retain the evidence and explain why before declaring the correction complete.

## References

[SolidCraft workspace](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/Cargo.toml), [layers](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/docs/layers.md), [affected packages](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/scripts/ci/affected.py), [CI](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/.github/workflows/ci.yml). See issue #30 for review and baseline.

First-stage policy: known build infrastructure changes on temporary PRs select Linux build/test/runtime, with explicit GUI/control/performance/Windows added as needed. DEV infrastructure integration and stable/full runs retain all checks on both platforms. Unknown paths remain conservative and now include runtime. Known product entrypoint/connection/editor changes select runtime so the feature-enabled product is exercised. This changes minimum development scope, not final migration acceptance. Existing explicit local feature-off build/test remains available. No change to the optimized profile in this first measurement.

Workspace migration: extract protocol from CAD command sequences, retaining all original protocol tests in control and CAD/owner tests in core. Model execution exposes neutral callbacks (Result<Value, String>), translating errors to the upstream facade internally; no Forge Runtime types in core. Box authorization moves to core. UI owns editor and calls core; app is only startup/CLI. The source-size limit is shared by the lightweight model-execution crate even when its optional Runtime feature is off. Move the reference example to its owning package and build it with the app in one Cargo invocation. Ordinary Cargo tests cover the workspace with the engine disabled; feature-enabled tests cover all packages and app integration tests. A one-time Cargo-generated workspace lock is necessary because the local environment has no Cargo; a temporary hosted resolution-only job is not product acceptance and will be removed before qualification. Compare all external package identities before accepting the generated lock. Package-specific CI selection and profile/cache measurements follow after the split compiles.

Workspace lock candidate 48279165476 was generated by standard Cargo update --workspace. All 365 previous package identities retained; exactly four new local package identities, no external version/source/checksum changes. Candidate artifact 16271063477 ZIP SHA-256 fbed062f9df5cc873a6ab98202beb1339ce650312afe8c1b02bd30d4cd0d5fec; lock 93725 bytes SHA-256 719840091730353d4fd1fe4caa68b409c784da77dd78c5978f79221d6ffc6f7a. Metadata confirms five packages and agreed direct dependencies. Remove temporary workflow and use --locked for real checks. Explicit Linux performance selection measures same-profile warm and UI edit, records Cargo compiled/fresh package names, restores source and checks that Control, Core and Model Execution remain unchanged. No cross-run cache yet; isolate the crate split.

Cache experiment after uncached workspace verification: use Swatinem/rust-cache@v2 with configuration/profile key, workspace-crate caching enabled and failed-run saving disabled. Its standard action includes compiler/environment/manifests in the key and disables incremental compilation. Record exact hit, initial target and CARGO_INCREMENTAL in plan; capture compiled/fresh packages for the application build and GUI-edit experiment. The upstream action documentation warns that caching workspace crates is often ineffective because fresh checkout timestamps invalidate them. Do not invent reuse from a hit; test actual compiled packages. No custom timestamp or cache machinery. If cold cache population or restore cost is excessive, record it; compare another run of the same source/profile with restored cache. Profile optimization is still a separate candidate, not changed in this cache experiment.

Next scope refinement: derive test package selection from Cargo metadata and changed-path ownership, including reverse dependencies. Shared manifest/lock/tooling, unknown scope and full acceptance use all packages. UI-only source edits use feature-enabled application but no guest/reference-example run, and test UI/app only. Control-only source edits use feature-enabled application with control/core/UI/app tests, no guest execution; the independent control package can also be tested directly with Cargo without GUI or engine. Keep configuration selection distinct from the actual Runtime verification task. This code is prepared after the cache commit; do not combine it with the cache-reuse measurement or claim it qualified before its own run.

Cold compiler timing review from 48279600227: Cranelift codegen 145.61 s, vello_cpu 47.17 s, egui 44.25 s, Wasmtime 41.75 s, x11rb-protocol 41.01 s. These Cargo unit durations overlap; do not sum them as wall time. Own control 2.11 s, model-execution 7.16 s, core 4.11 s, UI 2.29 s and app 0.46 s. Cold build cost is dominated by external dependencies, not the five local crates. The measured same-target UI edit compiled only UI/app in 1.361 s. The next profile experiment should compare the current model profile with SolidCraft-style single dev profile (workspace opt-level 0, line-tables-only debug; non-workspace dependencies opt-level 2, no debug) to allow common dependency reuse between feature selections, then consider lower optimization for expensive GUI dependencies if initialization/GUI checks remain acceptable. Measure cold and warm runs with identical scope/cache settings and actual guest preparation. Do not select or claim the profile before measurement. Synthetic unit-test timing lines must be suppressed so reports cannot mistake them for real commands; staged tests now redirect fixture output.

## Profile experiment

Cache run 48282088991 restored 397156395 bytes and reused 205 external Cargo units; all five local packages rebuilt on checkout. Application compilation 7.200 s, job span 85.165 s (includes guest, performance and GUI checks). The initial cache miss run compiled in 243.877 s. Same-target GUI edit 1.377 s, only UI and app. Restore took 14.642 s. This proves external dependency reuse across hosted runs, not local library reuse across checkout timestamps. Do not invent a local crate timestamp cache.

Candidate: one dev profile (local packages opt-level 0 and line tables, dependencies opt-level 2 and no debug), same compiler, package set, exact guest and verification scope. Retain the existing cache action and configuration key for this comparison. Both feature selections use target/debug and Cargo fingerprints. The initial candidate must be cold with respect to compiled units; a restored incompatible cache is not proof of reuse. Measure runtime load, model execution, cold compilation, unchanged and GUI rebuild, job span. Keep the prior measured model-profile commit available for comparison. Windows acceptance and the permanent choice follow evidence, not the profile name. Package provenance must record the selected profile, not a hardcoded model value.


## Preserve the verified executable

Explicit performance checks temporarily edit and rebuild UI source. Run these immediately after the selected build and before product tests, so CLI, GUI, CAD and packaging use the restored application rather than a later rebuild. If performance fails, block subsequent product checks because source restoration or the final executable is unproven. Ordinary iterations still have one build. The independent desktop model evidence records the executable SHA-256; Windows packaging refuses a binary not matching that evidence. Verify this binding with a fixture and preserve the original I012 package unchanged. This corrects an ordering risk, not an observed package corruption.


## Profile candidate B

Candidate A (48285088295) passed: 268.172 s cold application build, 3.498 s Rust tests, 0.621 s UI edit, Runtime load 13.537 s. The same-target rebuild improved but the cold target was missed. Cargo timing shows both syn versions spent 28.40/26.41 s instead of 3.62/3.40 s in the model profile. The wildcard package override takes precedence over build-override (Cargo Book, https://doc.rust-lang.org/cargo/reference/profiles.html#overrides). Both syn packages are build-time macro dependencies in this graph. Candidate B lowers non-workspace default optimization to 1 (no debug info), uses opt-level 0 for both recorded syn versions, and keeps opt-level 2 for the Forge host and four main Wasmtime/Cranelift crates. This is a profile-level experiment, not evidence that any single override is causal. Opt-level 1 may share generic code between crates. Preserve the same exact lock, product build and Runtime/GUI scope, and check cold wall time, guest load/run time, UI rebuild and tests. Accept only if the total cold time improves and guest execution remains practical; retain candidate A and original model profile in history. Do not start a second cold build solely to fill time.


## Profile candidate C and cache-key correction

Candidate B passed run 48286498998 but compiled all 210 package entries in 258.244 s even though the cache action reported an exact hit. Candidate A and B have the same default rust-cache key because the action did not differentiate the profile edits. The existing cache cannot be replaced on exact hit. This is a real cache-key defect for profile experiments, not proof that Cargo reused compiled dependencies. Include the standard GitHub hashFiles('Cargo.toml') in the action key to distinguish root profile settings. Return to default dependency-only saving (all five local packages rebuilt on a new checkout even with workspace caching). No custom cache implementation.

Candidate B improved syn compilation to 4.23/3.96 s and local rebuild to 0.806 s; the cold target remains missed, Cranelift codegen took 156.34 s, Runtime load 15.611 s. Candidate C changes only that crate's optimization to the level-1 external default, while the Forge host and three Wasmtime boundary packages stay at level 2. Compare the same Linux build/test/runtime/gui/performance scope and exact guest. Proposed decision: cold compilation below 235.277 s and synthetic guest load at most 20 s (roughly 25% above B's observed load), with no failed functional check; record actual values and limitations. Do not select solely on cold time. If not met, choose the best measured practical development configuration and keep unmet cold goal open. The root manifest key deliberately isolates the experiment; the next same-profile run must show actual cache reuse.


## Final workspace policy cleanup

Remove the old src/** and tests/** rules after the migrated workspace is verified. Current crate paths own the minimum checks; unknown paths remain conservative (including old deleted sources in this migration). Package manifests and toolchain changes are build infrastructure and require full DEV integration; temporary PRs retain focused Linux minimum plus explicit final acceptance. Tests use actual new paths. Restore rust-cache's default dependency-only saving: the measured restored run rebuilt all five local packages despite workspace caching, so persisting their outputs gave no demonstrated reuse. Existing exact-hit caches may still contain the old outputs; do not claim a measured cache-size reduction until a new save/restore. Keep the candidate C root-manifest cache key unchanged. Distinguish the actual Cargo profile dev from its output directory debug in plans and package provenance; use the latter in the cache namespace so the measured candidate C cache remains valid.


## Selected development profile

Candidate C passed Linux 48287824159: empty target, 186.758 s application compilation, 0.141 s unchanged rebuild, 0.675 s UI edit (UI/app only, 208 fresh), 3.684 s Rust tests, 12.502 s guest initialization and 19.167 s reference consumer execution. The cold and initialization targets defined above were met on this observation. Cranelift codegen took 103.01 s (overlapping Cargo unit time). Standard cache saved 346632926 B under the root-manifest-specific key. Candidate C selected for final verification; no controlled statistical speedup claim. The actual original I012 Linux synthetic load was 10.128 s on another runner, later model-profile cached run 15.226 s, so compare with scope and runner noise disclosed. Final Linux/Windows acceptance runs build,test,runtime,gui,control, without repeating deliberate performance edits on Windows. The cache-enabled Linux acceptance must show reuse of the unchanged profile. The manual I012 checkpoint and DEV merge remain separate.
