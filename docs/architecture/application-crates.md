# Application crates

One Cargo workspace and lock. Each arrow is a direct local dependency.

```text
apps/remote ──────> crates/ui
    │                   │
    └─────────────> crates/core
                       │     │
            crates/control   crates/model-execution
                  TCP              Forge Runtime (optional)
```

| Package | Owns |
| --- | --- |
| cbpf-remote-control | TCP, authentication, protocol, transport deadlines and safe diagnostics |
| cbpf-remote-model-execution | Model thread, verified guest, neutral callback channel and Runtime adapter |
| cbpf-remote-core | CAD worker, connection state, document ownership, command validation and coordination |
| cbpf-remote-ui | egui presentation and local editor |
| cbpf-remote | Startup, CLI and application lifecycle |

Control has only serde_json as a direct external dependency. The model-execution crate does not import Control or UI. Core translates between their contracts, and does not import Forge Runtime types. UI cannot access the socket. Cargo metadata is checked against the direct dependency boundaries before compiling.

Test the communication library independently:

```sh
cargo test --locked -p cbpf-remote-control
```

Test the workspace without activating the engine:

```sh
cargo test --locked --workspace
```

Test the Runtime-enabled workspace:

```sh
cargo test --locked --workspace --profile model --features cbpf-remote/model-runtime
```

The root CI settings select a single application build. For source-only changes, Cargo metadata selects the changed crates and their reverse dependencies. GUI-only changes test UI and app, not the independent communication/Runtime unit tests. Shared configuration, unknown paths and full runs select every crate. The GUI product still includes Runtime, but its guest execution check and reference example build are not selected for a GUI-only change. Standard Cargo dependency invalidation and linking still apply. A change to UI should not compile unchanged control or model-execution with an existing matching target. Measure this rather than assuming it.
