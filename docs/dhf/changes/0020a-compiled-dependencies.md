# I020a — Reuse compiled dependencies (#83)

## 1. Purpose

An ordinary GUI change must not rebuild RustPython, egui or other unchanged external dependencies on each hosted runner.

## 2. Change and requirements

Keep the existing single executable, Cargo workspace, lockfile, CI task selection and independent build-image maintenance. I028 showed that an existing-target GUI edit and link takes 2.108 s on Linux and 4.422 s on Windows, but fresh hosted runners rebuilt dependencies for 419.346 s and 709.297 s respectively. The prepared Linux image applies only to build/test-only scopes and its recorded input pin is stale. The last candidate image failed compilation during fresh-run qualification; the compiler's JSON diagnostic was not retained.

For ordinary hosted jobs that do not use the prepared image, use the standard Rust Cache GitHub action, pinned to its reviewed commit. Preserve compiled external dependency artifacts and Cargo source archives. Do not cache product executables, local workspace crates or incremental artifacts across jobs. Keep OS, architecture, toolchain, profiles, Cargo manifests and lockfile in the cache identity; include the hosted OS image family/revision. Cargo still verifies fingerprints and rebuilds changed dependencies. Keep incremental compilation for actual workspace edit measurements inside a single job; do not make a new custom cache or runtime. A cold cache seed or dependency change is recorded separately from an ordinary GUI edit.

The existing dependency-only Docker path remains a separate Linux option. Keep its exact reviewed digest and offline qualification gate. Make compiler diagnostics visible on failure; determine the previous failure before changing the recipe. The diagnostic retry (run 48508811453) identified `rust-lld: error: unable to find library -lffi` at the final application link, with zero external Rust packages rebuilt. Add Debian `libffi-dev` to the build image so the linker can resolve the system FFI library required by RustPython. The dependency-only dummy executable did not exercise this link. Verify the corrected recipe with actual mounted product source and offline Cargo before accepting it. The ordinary prepared-image job must also trust the two explicit mounted Git worktrees, `/work` and `/work/vendor/cbpf`, for its existing pinned-source verification. A local Git test with a differently owned checkout reproduced exit 128 (dubious ownership) when only the root was trusted; adding the exact submodule path resolved it. Do not disable Git ownership checks globally. No SolidCraft in the build image. Do not replace the image with an unqualified digest or add a new build service.

Every Cargo product build records compiler-artifact fresh flags, package IDs, workspace/external classification, result and elapsed time. The ordinary CI build still uses one Cargo command. Preserve full product qualification and final executable identity. A cache-hit flag alone is not evidence that a dependency was reused.

## 3. Acceptance criteria

- Qualify initial dependency preparation on both platforms, then run a separate hosted check against an actual GUI-only source change with identical dependency inputs.
- External compiler artifacts are all fresh on the second run, including RustPython. Identify the workspace crates compiled and measure build/link, cache restoration, tests and total job time. Require actual compiler evidence, not merely a restored directory or cache hit.
- Record cold preparation separately; distinguish cache miss, exact hit and Cargo rebuilding a stale artifact. Compare transfer time against recompilation time.
- Keep the existing fast incremental benchmark and the full Windows/Linux GUI, clipboard, palette and CAD checks for release candidates. Do not skip required checks to make the build appear faster.
- Restore working prepared-image qualification, report actual compiler errors and preserve the reviewed digest until the replacement passes offline.
- Do not rebuild an image on GUI-only or documentation changes. Dependency changes may require relevant dependency rebuilding; record actual fresh/rebuilt sets.

## 4. Status and verification history

Requested 10 December 2026 after I028 run 48498324662. Implementation choice: standard hosted Rust dependency cache where the existing prepared image cannot be used. This is an experiment to verify against actual timing and compiler evidence, not a proven speedup. I028 palette qualification remains independent; integrate I020a before I029.
