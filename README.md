# CBPF Remote

A desktop workbench for developing CBPF Python CAD models with SolidCraft.

Install Rust using rustup and the checked-in toolchain. Initialize the pinned build-only CBPF source: `git submodule update --init --depth 1`.

```sh
cargo build --locked
cargo run --locked
cargo test --locked
```

The application opens the CBPF Remote editor and connects directly to a running SolidCraft desktop. The command-line check is `cargo run --locked -- --hello`. The GUI uses egui with Glow (OpenGL). I026 is the single-executable candidate: RustPython, its standard library and CBPF are linked into the application. No system Python or companion runtime is required. Qualification is not yet complete. See the change document for the current scope.

CI selects tasks and platforms before starting runners. Ordinary development uses Linux and Rust TCP stub tests; real desktop and Windows checks are selected when required. See the build instructions for the shared local and hosted entrypoint.

See [development instructions](AGENTS.md), [plan](docs/plan.md), [build instructions](docs/build.md) and [design history](docs/dhf/README.md).
