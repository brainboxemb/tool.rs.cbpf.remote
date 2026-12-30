# CBPF Remote

> [!IMPORTANT]
> **Development discontinued — 30 December 2026.**
>
> Development of this standalone desktop workbench has ended. The existing editor, embedded Python runtime and SolidCraft integration are retained for historical reference. No new features, fixes, builds or releases are planned. For current Python CAD modeling development, see [CBPF](https://github.com/brainboxemb/lib.py.cad.cbpf) and the [CBPF model catalog](https://github.com/brainboxemb/2026-011-04.cad.cbpf.catalog). These are not replacements for the desktop editor.


A desktop workbench for developing CBPF Python CAD models with SolidCraft.

Install Rust using rustup and the checked-in toolchain. Initialize the pinned build-only CBPF source: `git submodule update --init --depth 1`.

```sh
cargo build --locked
cargo run --locked
cargo test --locked
```

The application opens the CBPF Remote editor and connects directly to a running SolidCraft desktop. The command-line check is `cargo run --locked -- --hello`. The GUI uses egui with Glow (OpenGL). I026 is the qualified single-executable baseline: RustPython, its standard library and CBPF are linked into the application. No system Python or companion runtime is required. Automated Linux and Windows qualification passed. The maintainer confirmed the Windows ZIP works. I030r forwards CBPF modeling requests to the explicit SolidCraft document without a primitive-specific dispatch table. The representative integration qualification includes the maintainer's FlexBenchDog. See the [user guide](docs/user-guide.md) for the current editor, Explorer, project and connection workflow. See the [product architecture](docs/architecture/product.md) and [I026](docs/dhf/changes/0026-single-executable.md).

CI selects tasks and platforms before starting runners. Ordinary development uses Linux and Rust TCP stub tests; real desktop and Windows checks are selected when required. See the build instructions for the shared local and hosted entrypoint.

See [development instructions](AGENTS.md), [plan](docs/plan.md), [build instructions](docs/build.md) and [design history](docs/dhf/README.md).

## License

Remote-owned source is licensed under the [MIT License](LICENSE). Retained upstream notices are in [LICENSES](LICENSES/); dependencies and bundled resources retain their own licenses. Public binary distribution requires the applicable third-party notices.
