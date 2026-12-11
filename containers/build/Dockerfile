# Remote build environment: no SolidCraft, desktop fixture or product sources.
FROM rust:1.99.1-bookworm@sha256:e6f2cff35d0f309acf8433b4f05878ed77092602c5065cc81801177da0bb3a9c AS rust
FROM python:3.12-slim-bookworm@sha256:935c3c5b12357a7e10caa9c1e6ca5692344d97cf229832ef584be2cec9fc03df

ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH \
    CARGO_TARGET_DIR=/opt/remote-target \
    CARGO_PROFILE_DEV_DEBUG=0 \
    CARGO_PROFILE_TEST_DEBUG=0 \
    PYTHONPATH=/work/modules/ci/src:/work/modules/build/src:/work/modules/verification/src \
    PYTHONDONTWRITEBYTECODE=1 \
    PIP_DISABLE_PIP_VERSION_CHECK=1

COPY --from=rust /usr/local/rustup /usr/local/rustup
COPY --from=rust /usr/local/cargo /usr/local/cargo

RUN apt-get update \
    && apt-get install -y --no-install-recommends gcc libc6-dev libffi-dev pkg-config git ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && python -m pip install --no-cache-dir PyYAML==6.0.2 \
    && rustup target add wasm32-unknown-unknown \
    && rustc --version && cargo --version

# Size-optimized external dependencies only. Local workspace code remains
# unoptimized, and assertions and overflow checks remain enabled.
RUN printf '%s\n' \
    '[profile.dev.package."*"]' 'opt-level = "s"' 'codegen-units = 1' \
    'debug-assertions = true' 'overflow-checks = true' \
    '[profile.test.package."*"]' 'opt-level = "s"' 'codegen-units = 1' \
    'debug-assertions = true' 'overflow-checks = true' > /usr/local/cargo/config.toml

# CI checks need debug assertions, not hundreds of MB of debugger symbols.
# Local Cargo development outside this image keeps its normal debug profile.

# Use the same path for the real workspace. Only manifest/lock inputs enter
# this layer. The dummy local targets are removed before the image is usable.
LABEL org.opencontainers.image.source="https://github.com/brainboxemb/tool.rs.cbpf.remote"
WORKDIR /work
COPY Cargo.toml Cargo.lock ./
COPY crates/control/Cargo.toml crates/control/Cargo.toml
COPY crates/model-execution/Cargo.toml crates/model-execution/Cargo.toml
COPY crates/model-guest/Cargo.toml crates/model-guest/Cargo.toml
RUN mkdir -p src crates/control/src crates/model-execution/src crates/model-guest/src crates/model-execution/tests \
    && printf 'fn main() {}\n' > src/main.rs \
    && printf 'fn main() {}\n' > crates/model-guest/build.rs \
    && touch crates/control/src/lib.rs crates/model-execution/src/lib.rs crates/model-guest/src/lib.rs \
    && touch crates/model-execution/tests/wasm_validation.rs crates/model-execution/tests/wasm_execution_probe.rs crates/model-execution/tests/wasm_cad.rs \
    && cargo build --locked \
    && cargo test --locked --no-run \
    && CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='--cfg=getrandom_backend="unsupported" -Clink-arg=--max-memory=268435456 -Clink-arg=-zstack-size=16777216' cargo build --locked -p cbpf-remote-model-guest --features execution-test --target wasm32-unknown-unknown --profile guest \
    && cargo clean --locked -p cbpf-remote-model-guest --target wasm32-unknown-unknown --profile guest \
    && cargo clean --locked -p cbpf-remote -p cbpf-remote-control -p cbpf-remote-model-execution \
    && rm -rf /work/src /work/crates /work/Cargo.toml /work/Cargo.lock \
    && test ! -f /opt/remote-target/debug/cbpf-remote \
    && rm -rf /usr/local/cargo/registry/src

CMD ["cargo", "build", "--locked"]
