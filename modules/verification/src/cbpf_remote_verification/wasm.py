"""Compile and run the actual no-import CBPF guest, independent of the GUI."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from cbpf_remote_build.build import EVIDENCE, cargo_command, measured, target_directory

TARGET = "wasm32-unknown-unknown"


def validation(source: Path, revision: str) -> None:
    if subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip() != revision:
        raise ValueError("Wrong pinned CBPF source")
    if subprocess.check_output(["git", "-C", str(source), "status", "--porcelain"], text=True).strip():
        raise ValueError("Modified pinned CBPF source")
    for name in ("wasm-identity.json", "wasm-validation.json", "wasm-epoch.json"):
        (EVIDENCE / name).unlink(missing_ok=True)
    measured("WASM target setup", ["rustup", "target", "add", TARGET])
    env = dict(os.environ,
               CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='--cfg=getrandom_backend="unsupported" -Clink-arg=--max-memory=268435456 -Clink-arg=-zstack-size=16777216')
    cargo_command("Actual CBPF WASM guest build", ["cargo", "build", "--locked", "-p",
                  "cbpf-remote-model-guest", "--target", TARGET, "--profile", "guest"], "wasm-guest", env=env)
    guest = (target_directory() / TARGET / "guest/cbpf_remote_model_guest.wasm").resolve()
    with guest.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    identity = {"target": TARGET, "cbpf_revision": revision, "bytes": guest.stat().st_size,
                "sha256": digest, "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip()}
    (EVIDENCE / "wasm-identity.json").write_text(json.dumps(identity, indent=2)+"\n", encoding="utf-8")
    env.update(CBPF_WASM_GUEST=str(guest), CBPF_TEST_SOURCE=str(source),
               CBPF_TEST_PYTHON=sys.executable, CBPF_TEST_EVIDENCE=str(EVIDENCE.resolve()),
               CBPF_WASM_TEST_SECRET="synthetic-host-only-environment-marker")
    cargo_command("Wasmtime CBPF validation tests", ["cargo", "test", "--locked", "-p",
                  "cbpf-remote-model-execution", "--features", "wasm-execution-probe",
                  "--lib", "--test", "wasm_validation", "--", "--include-ignored", "--nocapture"],
                  "wasm-validation", env=env)
    evidence = json.loads((EVIDENCE / "wasm-validation.json").read_text(encoding="utf-8"))
    if evidence.get("imports") != 0 or evidence.get("guest_bytes") != identity["bytes"]:
        raise ValueError("Missing or mismatched WASM validation evidence")
    epoch = json.loads((EVIDENCE / "wasm-epoch.json").read_text(encoding="utf-8"))
    if epoch.get("resource") != "Interrupt" or epoch.get("progress") != 2:
        raise ValueError("Missing independent WASM epoch interruption evidence")
    execution_probe(source, revision, env)


def execution_probe(source: Path, revision: str, env: dict) -> None:
    """Build the same guest with one explicit test-only command capability."""
    for name in ("wasm-execution-identity.json", "wasm-execution-probe.json"):
        (EVIDENCE / name).unlink(missing_ok=True)
    # This runs after zero-import qualification. Keep its identity separate.
    cargo_command("Actual CBPF WASM execution probe build", ["cargo", "build", "--locked", "-p",
                  "cbpf-remote-model-guest", "--features", "execution-test", "--target",
                  TARGET, "--profile", "guest"], "wasm-execution-guest", env=env)
    guest = (target_directory() / TARGET / "guest/cbpf_remote_model_guest.wasm").resolve()
    with guest.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    identity = {"target": TARGET, "cbpf_revision": revision, "bytes": guest.stat().st_size,
                "sha256": digest, "features": ["execution-test"],
                "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip()}
    (EVIDENCE / "wasm-execution-identity.json").write_text(json.dumps(identity, indent=2)+"\n", encoding="utf-8")
    env = dict(env, CBPF_WASM_EXECUTION_GUEST=str(guest))
    cargo_command("Wasmtime CBPF command probe", ["cargo", "test", "--locked", "-p",
                  "cbpf-remote-model-execution", "--features", "wasm-execution-probe",
                  "--test", "wasm_execution_probe", "--", "--include-ignored", "--nocapture"],
                  "wasm-execution-probe", env=env)
    evidence = json.loads((EVIDENCE / "wasm-execution-probe.json").read_text(encoding="utf-8"))
    if (evidence.get("imports") != ["remote.command"] or evidence.get("synthetic") is not True
            or evidence.get("guest_bytes") != identity["bytes"]):
        raise ValueError("Missing or mismatched WASM command probe evidence")
