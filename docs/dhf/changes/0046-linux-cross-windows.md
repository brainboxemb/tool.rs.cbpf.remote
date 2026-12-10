# I046 — Linux-hosted Windows build (#141)

## Goal

Compile the Windows product on Linux and reserve Windows runners for checks that actually require Windows. Preserve the existing MSVC target, one executable, pinned Rust/CBPF inputs, ordinary Cargo and current runtime acceptance until the new route is proven.

## Change and requirements

The maintainer approved this direction on 10 December 2026. Start with an opt-in cross-build experiment using the existing build module and CI runner. Do not remove any required native qualification in the experiment. No new runner is needed solely for the cross-build when Linux already runs. The cross tool is a build-only dependency: cargo-xwin v0.24.2 with verified upstream archive SHA256, Clang/LLD, Rust x86_64-pc-windows-msvc standard library, and the Microsoft SDK/CRT acquired by cargo-xwin. Its upstream documentation makes use subject to Microsoft's license; no SDK content is published. Exact SDK/CRT pin and license review are prerequisites for permanent adoption. The experimental build records selected tool and cache identity, and must not imply SDK reproducibility before it is established.

Use a separate Cargo target directory for target outputs under the existing target root; leave the Linux executable unchanged. Build the actual product, not Hello World. Record the Windows PE machine (AMD64), GUI subsystem, exact checkout, SHA256, size and compiler freshness. A cross-build is not runtime qualification. Keep experimental evidence separate from the existing accepted native Windows preview.

After successful compilation, verify the exact cross-built EXE on Windows with existing workbench and SolidCraft checks without recompiling it. Check hash before and after. Windows-target tests must not be silently skipped; investigate cross-built test executables and run them on Windows if needed. No Wine result substitutes for real Windows/SolidCraft verification. Compare same profile and cache conditions including setup, transfer and total time before changing permanent runner policy. No changes to model execution or sandbox behavior.

## Verification specification

| ID | Input / method | Expected result |
| --- | --- | --- |
| V01 | Existing planner and module tests; explicit experimental selection | Cross task on Linux only; no ordinary or stable change silently loses existing checks. |
| V02 | Pinned cross tool archive, Rust target, SDK/CRT and compiler | Archive digest verified; exact tool/target versions and available SDK identity recorded; no SDK publication. |
| V03 | Actual CBPF Remote build with locked dependencies and pinned CBPF | Valid AMD64 GUI PE, exact executable hash and source identity; Linux binary unchanged. |
| V04 | Repeat unchanged target build | Actual separate measured timings and compiler freshness; no invented savings. |
| V05 | Run exact Linux-built bytes on Windows | Existing GUI, linked model execution and SolidCraft geometry/preservation tests pass; no product rebuild; hash unchanged. |
| V06 | Normal development and stable promotion after adoption | Linux produces targets on the same runner; Windows runtime checks only where required; complete stable qualification; compare total feedback. |

## Staging

A: opt-in real cross-build proof and measurements, including a separate native Windows baseline. B: exact binary Windows verification and existing cross-built Rust harnesses, with no second Windows compilation job for the explicit experiment. Verify the Windows-target dependency graphs on Linux and recompute the bound CI plan on Windows. Do not remove required tests. C: permanent Linux-first policy and prepared dependencies. The experiment is not a distributable product or a change to the existing release qualification.
