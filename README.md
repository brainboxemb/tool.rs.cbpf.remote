# CBPF Remote

A desktop workbench for developing CBPF Python CAD models with SolidCraft. The previous Remote workbench is the user-interface and functional reference; the new application rebuilds its implementation with clear responsibilities and fast development feedback.

See the [product purpose and architecture baseline](docs/architecture/product.md) for the proposed product scope, existing workbench comparison and single-executable requirement.

Install Rust using rustup and the checked-in toolchain.

```sh
cargo build --locked
cargo run --locked
cargo test --locked
```

The application opens the CBPF Remote editor and connects directly to a running SolidCraft desktop. The command-line check is `cargo run --locked -- --hello`. The GUI uses egui with Glow (OpenGL). The historical I023 implementation executes CBPF through RustPython, but its separate worker executable and resource directory were rejected by the maintainer. The required self-contained executable is not yet qualified. See the build instructions for historical implementation details and current limitations.

CI selects tasks and platforms before starting runners. Ordinary development uses Linux and Rust TCP stub tests; real desktop and Windows checks are selected when required. See the build instructions for the shared local and hosted entrypoint.

See [development instructions](AGENTS.md), [plan](docs/plan.md), [build instructions](docs/build.md) and [design history](docs/dhf/README.md).
