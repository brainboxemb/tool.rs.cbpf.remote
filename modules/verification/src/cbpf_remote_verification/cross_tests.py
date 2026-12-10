"""Run relocated Windows Rust test harnesses without invoking Cargo."""
import json
import os
from pathlib import Path, PurePosixPath
import re
import sys

from cbpf_remote_build.build import EVIDENCE, measured
from cbpf_remote_build.cross_windows import TARGET, digest

GROUPS = {"application", "transport", "execution"}


def test_inventory(folder: Path, checkout: str, application: Path) -> list[tuple[dict, Path]]:
    folder = folder.resolve(strict=True)
    identity = json.loads((folder / "identity.json").read_text(encoding="utf-8"))
    if (identity.get("schema") != 1 or identity.get("checkout_sha") != checkout
            or identity.get("target") != TARGET or identity.get("application_sha256") != digest(application)):
        raise ValueError("Cross-built test identity mismatch")
    expected = {"identity.json"}
    result = []
    groups = set()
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
        groups.add(row["group"])
        result.append((row, path))
    if groups != GROUPS or {p.relative_to(folder).as_posix() for p in folder.rglob("*") if p.is_file()} != expected:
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
    with log_path.open("wb") as stream:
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
                    stream.write(getattr(error, "stdout", None) or b"")
                    stream.write(getattr(error, "stderr", None) or b"")
                    raise
                stream.write(output.stdout)
                stream.write(output.stderr)
                summary = re.findall(rb"test result: ok\. (\d+) passed; 0 failed; (\d+) ignored;", output.stdout)
                if len(summary) != 1:
                    raise ValueError("Missing or unexpected Rust test summary")
                passed, ignored = map(int, summary[0])
                observed.append({"group":group,"target":target,"arguments":arguments,
                                 "passed":passed,"ignored":ignored})
            if digest(path) != row["sha256"]:
                raise ValueError("Test executable changed")
    if digest(application) != before:
        raise ValueError("Rust tests changed the candidate application")
    (EVIDENCE / "cross-rust-tests.json").write_text(json.dumps(observed, indent=2)+"\n", encoding="utf-8")
