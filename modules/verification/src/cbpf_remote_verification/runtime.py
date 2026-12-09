"""Explicit Runtime consumer verification. Ordinary tests never invoke this task."""

import json
import os
from pathlib import Path
import tempfile

from cbpf_remote_build.build import EVIDENCE, measured
from cbpf_remote_build.runtime_input import acquire, digest, retain


def runtime(settings, ci, token=None):
    root = Path.cwd()
    lock = digest((root / "Cargo.lock").read_bytes())
    # Compile before acquiring the guest so a consumer compile error is cheap.
    measured("Runtime consumer build", settings["command"], timeout=900)
    measured("Runtime product tests", settings["test_command"], timeout=900)
    binary = root / "target/model/examples" / ("runtime_consumer.exe" if os.name == "nt" else "runtime_consumer")
    with tempfile.TemporaryDirectory(prefix="cbpf-runtime-input-") as directory:
        guest = acquire(Path(directory), settings, ci, token)
        print(f"Runtime guest: {guest.origin}, SHA-256 {guest.sha256}", flush=True)
        result = measured("Runtime consumer execution",
                          [str(binary), "--guest-dir", str(guest.directory), "--sha256", guest.sha256],
                          capture_output=True, text=True, timeout=180)
        print(result.stdout, end="", flush=True)
        if result.stderr:
            raise ValueError("Runtime consumer emitted unexpected stderr")
        lines = [line.removeprefix("I011_RUNTIME_REFERENCE ") for line in result.stdout.splitlines()
                 if line.startswith("I011_RUNTIME_REFERENCE ")]
        if len(lines) != 1:
            raise ValueError("Runtime consumer did not provide its result")
        evidence = json.loads(lines[0])
        evidence.update(guest_sha256=guest.sha256, guest_origin=guest.origin,
                        consumer_binary_bytes=binary.stat().st_size, cargo_lock_sha256=lock)
        (EVIDENCE / "runtime-check.json").write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
        retain(guest, EVIDENCE / "runtime-guest")
        product = root / "target/model" / ("cbpf-remote.exe" if os.name == "nt" else "cbpf-remote")
        evidence["model_product_binary_bytes"] = product.stat().st_size
        (EVIDENCE / "runtime-check.json").write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
    if digest((root / "Cargo.lock").read_bytes()) != lock:
        raise ValueError("Runtime consumer changed the committed lock")
