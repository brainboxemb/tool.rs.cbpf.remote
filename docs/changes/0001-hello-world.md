# I001 — Hello World baseline

Issue #1. Establish the smallest measurable Rust application before adding GUI, CAD, Python or sandbox features.

## Scope

One Rust package, one workspace, one committed lockfile, zero third-party dependencies. One executable prints Hello, world! and exits successfully. Use standard Cargo and a small CLI integration test. Linux and Windows CI builds and executes the binary, records timings and uploads the development binary.

## Acceptance

1. cargo build --locked and cargo test --locked pass on both platforms.
2. Actual executable prints exactly Hello, world! and exits zero.
3. Cargo.lock contains only the application package.
4. Record cold and immediate warm unchanged build, test, setup, upload and job time separately. No inferred cross-run cache or changed-source speed.
5. After integration, record exact commit, CI and artifact identities in docs/log.md.

## Out of scope

GUI, CAD, Python, WASM, Docker, custom build system and new dependencies.

## Status

Planned. No build result yet.
