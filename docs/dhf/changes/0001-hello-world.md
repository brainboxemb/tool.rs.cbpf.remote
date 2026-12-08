# I001 — Hello World baseline

Issue #1. Establish a small Rust application and measure its build time before adding dependencies.

## Scope

One Rust package, one workspace, one lockfile, no third-party dependencies. The executable prints Hello, world! and exits successfully. Use standard Cargo and one integration test. Linux and Windows CI build and run the binary, record timings and upload it.

## Acceptance

1. cargo build --locked and cargo test --locked pass on both platforms.
2. The executable prints Hello, world! and exits zero.
3. Cargo.lock contains only the application package.
4. Record cold and immediate warm unchanged build, test, setup, upload and job time separately. Do not infer cross-run cache or source-edit speed.
5. Record the final dev commit, CI and artifact identities after integration.

## Out of scope

GUI, CAD, Python, WASM, Docker and third-party dependencies.

## Design notes

2026-12-08: the maintainer requested separate DHF changes and session reports, independent continuation and plain engineering English. These rules are in AGENTS.md. No source, dependency or workflow changes are needed for this documentation correction.
