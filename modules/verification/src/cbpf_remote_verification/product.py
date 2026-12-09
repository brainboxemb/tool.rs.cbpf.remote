"""Product tests, dependency checks and CLI smoke."""

from pathlib import Path
import re
import subprocess

from cbpf_remote_build.build import EVIDENCE, measured


def package_names(tree: str) -> set[str]:
    return {re.sub(r" \(\*\)$", "", line) for line in tree.splitlines() if line.strip()}


def test(settings: dict, binary: Path, ci: bool) -> None:
    measured("Rust tests (including harness build)", settings["test_command"])
    tree = subprocess.check_output(
        ["cargo", "tree", "--locked", "--prefix", "none", "--format", "{p}",
         "--edges", "normal,build", *settings["tree_args"]], text=True, encoding="utf-8"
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
        subprocess.run(["git", "diff", "--exit-code", "--", "Cargo.lock", "Cargo.toml", "apps", "crates"], check=True)
    result = measured("CLI smoke", [str(binary), "--hello"], capture_output=True, timeout=30)
    if result.stdout not in (b"Hello, world!\n", b"Hello, world!\r\n") or result.stderr:
        raise ValueError("Unexpected CLI output")
