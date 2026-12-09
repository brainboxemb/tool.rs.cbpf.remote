# CBPF Remote

A Rust desktop tool for editing and running CBPF models in SolidCraft.

The I012 development checkpoint supports one centered Box, source-file editing and Run through the shared Forge Runtime. The manual Windows test is pending. See [Windows test instructions](docs/windows-test.md) and [integration plan](docs/plan.md).

## Develop

```sh
cargo build --locked -p cbpf-remote
cargo test --locked -p cbpf-remote-control
cargo test --locked --workspace
cargo build --locked --profile model -p cbpf-remote --features cbpf-remote/model-runtime
```

The feature-enabled application requires the exact qualified guest and manifest; see [build instructions](docs/build.md). The feature-off application supports the fixed TCP test box without the engine.

[Application crates](docs/architecture/application-crates.md) · [Build and CI](docs/architecture/build-ci.md) · [Development instructions](AGENTS.md) · [Design history](docs/dhf/README.md)
