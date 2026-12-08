# CBPF Remote

A Rust desktop tool focused on short development cycles and measured build performance.

Install Rust using rustup and the checked-in toolchain.

```sh
cargo build --locked
cargo run --locked
cargo test --locked
```

The application opens a window titled CBPF Remote with Hello, world! and a Close button. The command-line check is `cargo run --locked -- --hello`. The current GUI uses egui with Glow (OpenGL). No CAD, Python or WASM execution is included yet.

CI builds and tests the actual executable on Linux and Windows and uploads development binaries and measured timings.

See [development instructions](AGENTS.md), [plan](docs/plan.md), [build instructions](docs/build.md) and [design history](docs/dhf/README.md).
