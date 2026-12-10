"""Product tests, dependency checks and CLI smoke."""

from pathlib import Path
import hashlib
import json
import os
import re
import subprocess
import sys

from cbpf_remote_build.build import EVIDENCE, measured, cargo_command


def package_names(tree: str) -> set[str]:
    return {re.sub(r" \(\*\)$", "", line) for line in tree.splitlines() if line.strip()}


def verify_product_dependencies(*, target=None, evidence_name="cargo-tree") -> None:
    excluded_packages = ("wgpu", "wasmtime", "cranelift", "forge-wasmtime-probe")
    command = ["cargo", "tree", "--locked", "--prefix", "none", "--format", "{p}",
               "--edges", "normal,build"]
    if target:
        command.extend(["--target", target])
    tree = subprocess.check_output(command, text=True, encoding="utf-8")
    (EVIDENCE / f"{evidence_name}.txt").write_text(tree, encoding="utf-8")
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

def test(binary: Path, ci: bool) -> None:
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
    verify_product_dependencies()
    if ci:
        subprocess.run(["git", "diff", "--exit-code", "--", "Cargo.lock", "src/main.rs"], check=True)
    result = measured("CLI smoke", [str(binary), "--hello"], capture_output=True, timeout=30)
    if result.stdout not in (b"Hello, world!\n", b"Hello, world!\r\n") or result.stderr:
        raise ValueError("Unexpected CLI output")
