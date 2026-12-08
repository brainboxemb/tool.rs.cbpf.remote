# Build and performance

Use standard Cargo with the committed lockfile. Debug builds are the development baseline.

```sh
cargo build --locked --timings
cargo build --locked
cargo test --locked
cargo run --locked
```

The CI workflow runs these builds, tests the binary and uploads it with command timings. The first build starts without a project target cache. The second uses the same runner target directory. This does not measure source-edit rebuilds or cross-run caching.

Record setup, compile, test, executable check, upload and total CI time in every [DHF report](dhf/reports/README.md). Compare the same platform, toolchain, build profile and cache state. The goal is a usable development build within five minutes, not a guarantee.

Initial measured baseline: [I001-01](dhf/reports/I001-01.md).
