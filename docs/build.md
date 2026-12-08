# Build and performance

Use standard Cargo with the committed lockfile. Debug builds are the development baseline.

```sh
cargo build --locked --timings
cargo build --locked
cargo test --locked
cargo run --locked
```

The CI workflow runs these builds, tests the binary and uploads it with command timings. The first build starts without a project target cache. The second uses the same runner target directory. This does not measure source-edit rebuilds or cross-run caching.

Record setup, compile, test, executable check, upload and total CI time in every [DHF report](dhf/reports/README.md). Compare the same platform, toolchain, build profile and cache state. The goal is a usable development build within five minutes, not a guarantee.

Initial measured baseline: [I001-01](dhf/reports/I001-01.md).

## GUI

The development executable uses OpenGL 2.0 or later. Linux X11 requires libxkbcommon-x11-0 and an OpenGL driver; the hosted test uses Xvfb with software GL. The Windows hosted GUI test uses a checksum-pinned software OpenGL DLL in a temporary folder, not in the distributed application. Report its download/setup time separately from Rust compilation.

## Run the CI checks locally

From the repository root with PowerShell 7:

```powershell
./scripts/build.ps1
./scripts/test-gui.ps1
```

The first command measures Cargo builds and runs the CLI checks. The second runs the real window check using the installed graphics driver. CI passes -Ci to install its test-only graphics prerequisites and measure setup separately. Ordinary development can still use cargo build and cargo test directly.
