"""Product tests, dependency checks and CLI smoke."""

from pathlib import Path
import hashlib
import json
import os
import re
import subprocess

from cbpf_remote_build.build import EVIDENCE, measured


def package_names(tree: str) -> set[str]:
    return {re.sub(r" \(\*\)$", "", line) for line in tree.splitlines() if line.strip()}


def test(settings: dict, binary: Path, ci: bool) -> None:
    def digest():
        with binary.open("rb") as stream:
            return hashlib.file_digest(stream, "sha256").hexdigest()
    before = digest()
    try:
        result = measured("Tests", settings["command"], env=dict(os.environ, CBPF_TEST_EVIDENCE=str(EVIDENCE.resolve())),
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        output = result.stdout
    except subprocess.CalledProcessError as error:
        output = error.stdout or b""
        raise
    finally:
        if "output" in locals():
            (EVIDENCE / "rust-test-output.txt").write_bytes(output)
            print(output.decode("utf-8", errors="replace"), flush=True)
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
               for prefix in settings["excluded_packages"]):
            raise ValueError(f"Unexpected active dependency: {name}")
    if ci:
        subprocess.run(["git", "diff", "--exit-code", "--", "Cargo.lock", "src/main.rs"], check=True)
    result = measured("CLI smoke", [str(binary), "--hello"], capture_output=True, timeout=30)
    if result.stdout not in (b"Hello, world!\n", b"Hello, world!\r\n") or result.stderr:
        raise ValueError("Unexpected CLI output")
