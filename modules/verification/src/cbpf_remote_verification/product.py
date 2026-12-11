"""Product tests, dependency checks and CLI smoke."""

from pathlib import Path
import hashlib
import json
import os
import re
import subprocess
import sys
import shutil
import tempfile

from cbpf_remote_build.guest import execution_guest_path

from cbpf_remote_build.build import EVIDENCE, measured, cargo_command


def package_names(tree: str) -> set[str]:
    return {re.sub(r" \(\*\)$", "", line) for line in tree.splitlines() if line.strip()}


def test(binary: Path, ci: bool) -> None:
    excluded_packages = ("wgpu", "forge-wasmtime-probe", "rustpython-vm", "rustpython-stdlib", "rustpython-pylib")
    def digest():
        with binary.open("rb") as stream:
            return hashlib.file_digest(stream, "sha256").hexdigest()
    before = digest()
    # The helper retains the human test log under the existing report filename.
    cargo_command("Tests", ["cargo", "test", "--locked"], "rust-test",
                  env=dict(os.environ, CBPF_TEST_EVIDENCE=str(EVIDENCE.resolve()),
                           CBPF_TEST_PYTHON=sys.executable))
    after = digest()
    if before != after:
        raise ValueError("Application executable changed during its test run")
    (EVIDENCE / "test-binary.json").write_text(json.dumps({"sha256": after, "unchanged": True}), encoding="utf-8")
    tree = subprocess.check_output(
        ["cargo", "tree", "--locked", "--prefix", "none", "--format", "{p}",
         "--edges", "normal,build"], text=True, encoding="utf-8"
    )
    (EVIDENCE / "cargo-tree.txt").write_text(tree, encoding="utf-8")
    packages = package_names(tree)
    line = f"Active packages including application: {len(packages)}"
    print(line)
    with (EVIDENCE / "timings.txt").open("a", encoding="utf-8") as stream:
        stream.write(line + "\n")
    for package in packages:
        name = package.split()[0]
        if any(name == prefix or name.startswith(prefix + "-")
               for prefix in excluded_packages):
            raise ValueError(f"Unexpected active dependency: {name}")
    if "wasmtime" not in {package.split()[0] for package in packages}:
        raise ValueError("Product does not include the approved WASM host")
    if ci:
        subprocess.run(["git", "diff", "--exit-code", "--", "Cargo.lock", "src/main.rs"], check=True)
    result = measured("CLI smoke", [str(binary), "--hello"], capture_output=True, timeout=30)
    if result.stdout not in (b"Hello, world!\n", b"Hello, world!\r\n") or result.stderr:
        raise ValueError("Unexpected CLI output")
    verify_embedded_guest(binary)


def verify_embedded_guest(binary: Path) -> None:
    guest = execution_guest_path()
    if Path(os.environ["CBPF_EMBEDDED_WASM_GUEST"]).resolve() != guest:
        raise ValueError("Unexpected embedded guest input path")
    data = guest.read_bytes()
    executable = binary.read_bytes()
    if data not in executable:
        raise ValueError("Exact execution guest bytes missing from the built application")
    # Verify a relocated executable with no adjacent guest or runtime.
    with tempfile.TemporaryDirectory(prefix="cbpf-embedded-guest-") as directory:
        root = Path(directory)
        relocated = root / binary.name
        shutil.copy2(binary, relocated)
        model = root / "model.py"
        model.write_text("from cbpf import Box\nmodel = Box(1, 2, 3)\n", encoding="utf-8")
        env = dict(os.environ)
        env.pop("CBPF_EMBEDDED_WASM_GUEST", None)
        result = measured("Embedded guest model validation", [str(relocated), "--validate-model", str(model)],
                          cwd=root, env=env, capture_output=True, timeout=90)
        observed = json.loads(result.stdout)
        if observed != {"status": "valid", "diagnostic": None, "cad_executed": False}:
            raise ValueError("Embedded guest model validation failed")
        if result.stderr:
            raise ValueError("Unexpected embedded guest diagnostics")
    (EVIDENCE / "embedded-guest.json").write_text(json.dumps({
        "sha256": hashlib.sha256(data).hexdigest(), "bytes": len(data),
        "binary_sha256": hashlib.sha256(executable).hexdigest(),
        "embedded_bytes_verified": True, "relocated_validation": observed,
    }, indent=2) + "\n", encoding="utf-8")
