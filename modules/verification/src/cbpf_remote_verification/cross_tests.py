"""Run relocated Windows Rust test harnesses without invoking Cargo."""
import json
import os
from pathlib import Path, PurePosixPath
import re
import sys

from cbpf_remote_build.build import EVIDENCE, measured
from cbpf_remote_build.cross_windows import TARGET, digest

from cbpf_remote_build.cross_tests import GROUPS


def test_inventory(folder: Path, checkout: str, application: Path) -> list[tuple[dict, Path]]:
    folder = folder.resolve(strict=True)
    identity = json.loads((folder / "identity.json").read_text(encoding="utf-8"))
    if (identity.get("schema") != 1 or identity.get("checkout_sha") != checkout
            or identity.get("target") != TARGET or identity.get("application_sha256") != digest(application)):
        raise ValueError("Cross-built test identity mismatch")
    inventory = identity.get("targets")
    if (not isinstance(inventory, dict) or set(inventory) != set(GROUPS)
            or any(not isinstance(names, list) or not names or len(set(names)) != len(names)
                   or any(not isinstance(name, str) or not name for name in names)
                   for names in inventory.values())):
        raise ValueError("Invalid declared test target inventory")
    expected = {"identity.json"}
    result = []
    targets = {group: [] for group in GROUPS}
    names = set()
    for row in identity["tests"]:
        name = PurePosixPath(row["file"])
        if (len(name.parts) != 2 or name.parts[0] != row["group"]
                or row["group"] not in GROUPS or not re.fullmatch(r"[A-Za-z0-9_-]+\.exe", name.name)
                or name.as_posix().casefold() in names):
            raise ValueError("Invalid cross-built test filename")
        names.add(name.as_posix().casefold())
        path = folder / name
        if (path.is_symlink() or not path.is_file() or not path.resolve().is_relative_to(folder)
                or path.stat().st_size != row["bytes"] or digest(path) != row["sha256"]):
            raise ValueError("Cross-built test executable mismatch")
        expected.add(name.as_posix())
        targets[row["group"]].append(row["target"])
        result.append((row, path))
    if (any(sorted(targets[group]) != sorted(inventory[group]) for group in GROUPS)
            or {p.relative_to(folder).as_posix() for p in folder.rglob("*") if p.is_file()} != expected):
        raise ValueError("Incomplete or unexpected test artifact inventory")
    return result


def verify_tests(folder: Path, checkout: str, application: Path, source: Path) -> None:
    tests = test_inventory(folder, checkout, application)
    before = digest(application)
    root = Path.cwd().resolve()
    env = dict(os.environ, CBPF_TEST_BINARY=str(application.resolve()),
               CBPF_TEST_ROOT=str(root), CBPF_TEST_PYTHON=sys.executable,
               CBPF_TEST_EVIDENCE=str(EVIDENCE.resolve()), CBPF_TEST_SOURCE=str(source.resolve()))
    log_path = EVIDENCE / "cross-rust-test-output.txt"
    observed = []
    with log_path.open("wb") as stream, (EVIDENCE / "rust-test-output.txt").open("wb") as app_log:
        for row, path in tests:
            group, target = row["group"], row["target"]
            # The independent execution crate uses serial tests; its source-only
            # tests remain explicitly ignored until the pinned source is supplied.
            args = ["--test-threads=1", "--nocapture"] if group == "execution" else []
            commands = [args]
            if group == "execution" and target == "cbpf_source":
                commands.append(["--ignored", "--nocapture"])
            for arguments in commands:
                try:
                    output = measured(f"Windows test {group}/{target} {' '.join(arguments)}",
                                      [str(path), *arguments], capture_output=True,
                                      env=env, cwd=root, timeout=180)
                except Exception as error:
                    failure = (getattr(error, "stdout", None) or b"") + (getattr(error, "stderr", None) or b"")
                    stream.write(failure)
                    if group == "application":
                        app_log.write(failure)
                    raise
                output_bytes = output.stdout + output.stderr
                stream.write(output_bytes)
                if group == "application":
                    app_log.write(output_bytes)
                summary = re.findall(rb"test result: ok\. (\d+) passed; 0 failed; (\d+) ignored;", output.stdout)
                if len(summary) != 1:
                    raise ValueError("Missing or unexpected Rust test summary")
                passed, ignored = map(int, summary[0])
                if passed == 0 and not (group == "execution" and target == "cbpf_source"
                                        and "--ignored" not in arguments and ignored > 0):
                    raise ValueError("Rust harness ran no expected tests")
                observed.append({"group":group,"target":target,"arguments":arguments,
                                 "passed":passed,"ignored":ignored})
            if digest(path) != row["sha256"]:
                raise ValueError("Test executable changed")
    if digest(application) != before:
        raise ValueError("Rust tests changed the candidate application")
    (EVIDENCE / "cross-rust-tests.json").write_text(json.dumps(observed, indent=2)+"\n", encoding="utf-8")
    (EVIDENCE / "test-binary.json").write_text(json.dumps({"sha256": before, "unchanged": True}), encoding="utf-8")
