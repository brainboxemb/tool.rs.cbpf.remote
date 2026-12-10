"""Compile the existing Rust test harnesses for Windows on Linux.

Separate test artifacts are not part of the one-executable product.
"""
import json
from pathlib import Path
import shutil

from .build import EVIDENCE, cargo_command
from .cross_windows import TARGET, digest

# These are Cargo package groups already exercised by the native qualification,
# not a second list of individual tests. Preserve default application features
# and the independent (non-embedded) crate test graphs.
GROUPS = (
    ("application", []),
    ("transport", ["-p", "cbpf-remote-control"]),
    ("execution", ["-p", "cbpf-remote-model-execution"]),
)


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
    for group, flags in GROUPS:
        evidence_name = f"cross-tests-{group}"
        cargo_command(f"Windows cross-build tests ({group})",
                      ["cargo", "xwin", "test", "--locked", "--target", TARGET,
                       "--no-run", *flags], evidence_name, env=env)
        evidence = json.loads((EVIDENCE / f"{evidence_name}-compiler.json").read_text(encoding="utf-8"))
        folder = output / group
        folder.mkdir()
        for name, path in test_artifacts(evidence, target_root):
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
        "application_sha256": original, "tests": rows,
    }, indent=2) + "\n", encoding="utf-8")
