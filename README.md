# CBPF Remote

A new Rust desktop tool focused on short development cycles and measured build performance. I001 is a dependency-free command-line Hello World, not a replacement for the existing Remote yet.

Install Rust using rustup and the checked-in toolchain.

```sh
cargo build --locked
cargo run --locked
cargo test --locked
```

Expected output: `Hello, world!`

CI builds and tests the actual executable on Linux and Windows and uploads development binaries and measured timings.

See [development instructions](AGENTS.md), [plan](docs/plan.md), [build instructions](docs/build.md) and [design history](docs/dhf/README.md).
