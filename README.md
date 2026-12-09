# CBPF Remote

A Rust desktop tool focused on short development cycles and measured build performance.

Install Rust using rustup and the checked-in toolchain.

```sh
cargo build --locked
cargo run --locked
cargo test --locked
```

The application opens the CBPF Remote editor and connects directly to a running SolidCraft desktop. The command-line check is `cargo run --locked -- --hello`. The GUI uses egui with Glow (OpenGL). I023 is a candidate for bundled RustPython model execution, without a system Python installation or Forge Runtime. The ordinary GUI build does not include the separate worker binary or its source resources; the complete qualification bundle does. See the build instructions for the current trusted-source scope and qualification status.

CI selects tasks and platforms before starting runners. Ordinary development uses Linux and Rust TCP stub tests; real desktop and Windows checks are selected when required. See the build instructions for the shared local and hosted entrypoint.

See [development instructions](AGENTS.md), [plan](docs/plan.md), [build instructions](docs/build.md) and [design history](docs/dhf/README.md).
