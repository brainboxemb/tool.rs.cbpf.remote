# CBPF Remote

A Rust desktop tool focused on short development cycles and measured build performance.

Install Rust using rustup and the checked-in toolchain.

```sh
cargo build --locked
cargo run --locked
cargo test --locked
```

The application opens a CBPF Remote window with SolidCraft connection settings and Connect, Check and Disconnect actions. The command-line check is `cargo run --locked -- --hello`. The current GUI uses egui with Glow (OpenGL). The CLI can create a fixed test box in a running SolidCraft desktop. Python and WASM execution are not included yet.

CI selects tasks and platforms before starting runners. Ordinary development uses Linux and Rust TCP stub tests; real desktop and Windows checks are selected when required. See the build instructions for the shared local and hosted entrypoint.

See [development instructions](AGENTS.md), [plan](docs/plan.md), [build instructions](docs/build.md) and [design history](docs/dhf/README.md).
