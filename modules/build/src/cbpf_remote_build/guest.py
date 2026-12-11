"""Build the exact CBPF execution guest once for embedding and verification."""

import os
from pathlib import Path

from .build import cargo_command, measured, target_directory

TARGET = "wasm32-unknown-unknown"
RUSTFLAGS = '--cfg=getrandom_backend="unsupported" -Clink-arg=--max-memory=268435456 -Clink-arg=-zstack-size=16777216'


def guest_environment() -> dict:
    return dict(os.environ, CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS=RUSTFLAGS)


def execution_guest_path() -> Path:
    # The zero-import guest build replaces Cargo's ordinary output. Preserve
    # the exact execution guest separately, not a second dependency cache.
    return (target_directory() / "embedded-guest/cbpf_remote_model_guest.wasm").resolve()


def prepare_execution_guest(*, offline: bool = False, target_ready: bool = False) -> Path:
    if not offline and not target_ready:
        measured("WASM target setup", ["rustup", "target", "add", TARGET])
    command = ["cargo", "build", "--locked", "-p", "cbpf-remote-model-guest",
               "--features", "execution-test", "--target", TARGET, "--profile", "guest"]
    if offline:
        command.append("--offline")
    cargo_command("Actual CBPF WASM execution guest build", command,
                  "wasm-execution-guest", env=guest_environment())
    source = target_directory() / TARGET / "guest/cbpf_remote_model_guest.wasm"
    data = source.read_bytes()
    if not data.startswith(b"\x00asm\x01\x00\x00\x00") or not 8 < len(data) <= 128 * 1024 * 1024:
        raise ValueError("Invalid compiled execution guest")
    destination = execution_guest_path()
    destination.parent.mkdir(parents=True, exist_ok=True)
    if not destination.is_file() or destination.read_bytes() != data:
        temporary = destination.with_suffix(".tmp")
        temporary.write_bytes(data)
        temporary.replace(destination)
    return destination
