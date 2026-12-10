"""Compile the existing Rust test harnesses for Windows on Linux.

Separate test artifacts are not part of the one-executable product.
"""
import json
from pathlib import Path
import shutil
import subprocess

from .build import EVIDENCE, cargo_command
from .cross_windows import TARGET, digest

# These are Cargo package groups already exercised by the native qualification,
# not a second list of individual tests. Preserve default application features
# and the independent (non-embedded) crate test graphs.
GROUPS = {
    "application": "cbpf-remote",
    "transport": "cbpf-remote-control",
    "execution": "cbpf-remote-model-execution",
}


def expected_targets(metadata: dict) -> dict[str, list[str]]:
    """Bind the harness inventory to the actual workspace manifests."""
    packages = {p["name"]: p for p in metadata["packages"] if p["id"] in metadata["workspace_members"]}
    result = {}
    for group, name in GROUPS.items():
        targets = [row["name"] for row in packages[name]["targets"]
                   if row.get("test") and set(row["kind"]) & {"bin", "lib", "test"}]
        if not targets or len(set(targets)) != len(targets):
            raise ValueError(f"Invalid Cargo test target inventory: {group}")
        result[group] = sorted(targets)
    return result


def test_artifacts(evidence: dict, target_root: Path) -> list[tuple[str, Path]]:
    result = []
    seen = set()
    target_root = target_root.resolve()
    for row in evidence["artifacts"]:
        if not (row["workspace"] and row["test"] and row["executable"]):
            continue
        path = Path(row["executable"]).resolve(strict=True)
        if (not path.is_file() or path.suffix.lower() != ".exe"
                or not path.is_relative_to(target_root / TARGET / "debug")
                or path.name.casefold() in seen):
            raise ValueError("Invalid or duplicate cross-built test artifact")
        seen.add(path.name.casefold())
        result.append((row["target"], path))
    if not result:
        raise ValueError("No test executables in Cargo compiler evidence")
    return result


def compile_tests(target_root: Path, checkout: str, application: Path, env: dict) -> None:
    output = EVIDENCE / "cross-windows-tests"
    if output.exists():
        shutil.rmtree(output)
    output.mkdir()
    original = digest(application)
    rows = []
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version=1"], encoding="utf-8"))
    inventory = expected_targets(metadata)
    for group, package in GROUPS.items():
        evidence_name = f"cross-tests-{group}"
        cargo_command(f"Windows cross-build tests ({group})",
                      ["cargo", "xwin", "test", "--locked", "--target", TARGET,
                       "--no-run", "-p", package], evidence_name, env=env)
        evidence = json.loads((EVIDENCE / f"{evidence_name}-compiler.json").read_text(encoding="utf-8"))
        folder = output / group
        folder.mkdir()
        artifacts = test_artifacts(evidence, target_root)
        if sorted(name for name, _ in artifacts) != inventory[group]:
            raise ValueError(f"Cargo did not produce all declared test targets: {group}")
        for name, path in artifacts:
            copied = folder / path.name
            shutil.copyfile(path, copied)
            if digest(copied) != digest(path):
                raise ValueError("Test artifact copy mismatch")
            rows.append({"group": group, "target": name, "file": f"{group}/{path.name}",
                         "sha256": digest(copied), "bytes": copied.stat().st_size})
    if digest(application) != original:
        raise ValueError("Building tests changed the candidate application")
    (output / "identity.json").write_text(json.dumps({
        "schema": 1, "checkout_sha": checkout, "target": TARGET,
        "application_sha256": original, "targets": inventory, "tests": rows,
    }, indent=2) + "\n", encoding="utf-8")
