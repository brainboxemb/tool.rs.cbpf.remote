# CBPF Remote

A clean-slate Rust desktop tool focused on short development cycles and measured build performance. I001 is a dependency-free command-line Hello World, not a replacement for the existing Remote yet.

Install Rust using rustup and the checked-in toolchain.

```sh
cargo build --locked
cargo run --locked
cargo test --locked
```

Expected output: `Hello, world!`

CI builds and tests the actual executable on Linux and Windows and uploads the development binaries and measured timing evidence.

See [development rules](AGENTS.md), [plan](docs/plan.md), [build performance](docs/build.md), [I001](docs/changes/0001-hello-world.md) and [integration log](docs/log.md).
