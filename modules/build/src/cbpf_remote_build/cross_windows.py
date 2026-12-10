"""Opt-in Linux-hosted MSVC cross-build experiment. No runtime qualification."""

from contextlib import ExitStack
import hashlib
import json
import os
import platform
from pathlib import Path
import shutil
import struct
import subprocess
import tarfile
import tempfile
import urllib.request

from .build import EVIDENCE, cargo_command, measured, target_directory

TARGET = "x86_64-pc-windows-msvc"
VERSION = "0.24.2"
# Versions observed in the successful stage-A payload inventory.
SDK_VERSION = "10.0.26100"
CRT_VERSION = "14.44.17.14"
ARCHIVE = f"cargo-xwin-v{VERSION}.x86_64-unknown-linux-musl.tar.gz"
ARCHIVE_SHA256 = "b17075336a26dbbb11e6ad02c91b198da175f2fab7e252ca60cce532ab61337d"
URL = f"https://github.com/rust-cross/cargo-xwin/releases/download/v{VERSION}/{ARCHIVE}"


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def extract_tool(archive: Path, destination: Path) -> None:
    if digest(archive) != ARCHIVE_SHA256:
        raise ValueError("cargo-xwin archive SHA256 mismatch")
    with tarfile.open(archive, "r:gz") as bundle:
        members = [member for member in bundle if member.isfile()
                   and Path(member.name).name == "cargo-xwin"]
        if len(members) != 1 or members[0].size > 64 * 1024 * 1024:
            raise ValueError("Unexpected cargo-xwin archive inventory")
        # Extract only the expected regular file, never archive paths or links.
        with bundle.extractfile(members[0]) as source, destination.open("wb") as target:
            shutil.copyfileobj(source, target)
    destination.chmod(0o755)


def pe_identity(path: Path) -> dict:
    with path.open("rb") as stream:
        dos = stream.read(64)
        if len(dos) != 64 or dos[:2] != b"MZ":
            raise ValueError("Not a Windows PE executable")
        offset = struct.unpack_from("<I", dos, 60)[0]
        if offset < 64 or offset > path.stat().st_size - 96:
            raise ValueError("Invalid PE header offset")
        stream.seek(offset)
        pe = stream.read(96)
    if pe[:4] != b"PE\0\0" or struct.unpack_from("<H", pe, 4)[0] != 0x8664:
        raise ValueError("Expected AMD64 PE")
    if (struct.unpack_from("<H", pe, 20)[0] < 70
            or struct.unpack_from("<H", pe, 24)[0] != 0x20b
            or struct.unpack_from("<H", pe, 24 + 68)[0] != 2):
        raise ValueError("Expected PE32+ Windows GUI subsystem")
    return {"machine": "AMD64", "format": "PE32+", "subsystem": "Windows GUI",
            "bytes": path.stat().st_size, "sha256": digest(path)}


def cross_windows(checkout: str, cbpf_revision: str) -> None:
    if platform.system() != "Linux" or platform.machine() != "x86_64":
        raise ValueError("Cross-build experiment requires x86_64 Linux")
    output = EVIDENCE / "cross-windows"
    output.mkdir(parents=True, exist_ok=True)
    artifact = output / "cbpf-remote.exe"
    artifact.unlink(missing_ok=True)
    metadata_path = output / "identity.json"
    target = target_directory().resolve()
    exe = target / TARGET / "debug/cbpf-remote.exe"
    linux = target / "debug/cbpf-remote"
    linux_before = digest(linux) if linux.is_file() else None
    identity = {"schema": 1, "status": "incomplete", "checkout_sha": checkout,
                "cbpf_revision": cbpf_revision, "host": platform.platform(),
                "target": TARGET, "profile": "dev", "cargo_xwin": VERSION,
                "cargo_xwin_archive_sha256": ARCHIVE_SHA256,
                "sdk_version": SDK_VERSION, "crt_version": CRT_VERSION,
                "sdk_crt_pinned": True, "sdk_payload_hashes_independently_pinned": False,
                "runtime_verified": False,
                "initial_target_exists": (target / TARGET / "debug/deps").exists()}
    def save():
        metadata_path.write_text(json.dumps(identity, indent=2) + "\n", encoding="utf-8")
    save()
    # Do not place Microsoft's SDK/CRT or cargo-xwin under the uploaded artifact
    # or the Cargo target cache. This is a build-only acquisition.
    with ExitStack() as cleanup:
        # Keep linker paths stable on fresh hosted runners so Cargo fingerprints
        # can be reused later. Never put the SDK in an uploaded or cached folder.
        if os.environ.get("GITHUB_ACTIONS") == "true" and os.environ.get("RUNNER_TEMP"):
            root = Path(os.environ["RUNNER_TEMP"]) / f"cbpf-xwin-{VERSION}-{SDK_VERSION}-{CRT_VERSION}"
            root.mkdir()
            cleanup.callback(shutil.rmtree, root)
        else:
            root = Path(cleanup.enter_context(tempfile.TemporaryDirectory(prefix="cbpf-xwin-")))
        archive = root / ARCHIVE
        tool = root / "cargo-xwin"
        with urllib.request.urlopen(URL, timeout=60) as source, archive.open("wb") as destination:
            data = source.read(64 * 1024 * 1024 + 1)
            if len(data) > 64 * 1024 * 1024:
                raise ValueError("cargo-xwin archive exceeds limit")
            destination.write(data)
        extract_tool(archive, tool)
        env = dict(os.environ, PATH=str(root) + os.pathsep + os.environ["PATH"],
                   XWIN_CACHE_DIR=str(root / "sdk"), XWIN_ARCH="x86_64",
                   XWIN_SDK_VERSION=SDK_VERSION, XWIN_CRT_VERSION=CRT_VERSION)
        identity["rustc"] = subprocess.check_output(["rustc", "--version"], text=True).strip()
        identity["clang"] = subprocess.check_output(["clang", "--version"], text=True).splitlines()[0]
        identity["tool_version"] = subprocess.check_output(["cargo", "xwin", "--version"], env=env, text=True).strip()
        save()
        measured("Windows Rust target setup", ["rustup", "target", "add", TARGET])
        measured("Windows LLVM tools setup", ["rustup", "component", "add", "llvm-tools"])
        # cargo-xwin creates the lld-link alias from the Rust toolchain if
        # the hosted image does not expose a system lld-link on PATH.
        system_lld = shutil.which("lld-link")
        if system_lld:
            linker = [system_lld, "--version"]
        else:
            libdir = Path(subprocess.check_output(["rustc", "--print", "target-libdir"], text=True).strip())
            linker = [str(libdir.parent / "bin/rust-lld"), "-flavor", "link", "--version"]
        identity["lld"] = subprocess.check_output(linker, text=True).splitlines()[0]
        identity["lld_path"] = linker[0]
        save()
        measured("Windows SDK/CRT acquisition", ["cargo", "xwin", "cache", "xwin"], env=env)
        marker = root / "sdk/xwin/DONE"
        inventory = sorted(marker.read_text(encoding="utf-8").splitlines())
        if (f"Microsoft.VC.{CRT_VERSION}.CRT.Headers.base.vsix" not in inventory
                or not any(name.startswith(f"Win11SDK_{SDK_VERSION}_") for name in inventory)):
            raise ValueError("SDK/CRT payload inventory does not match version pins")
        identity["sdk_payload_inventory"] = inventory
        save()
        command = ["cargo", "xwin", "build", "--locked", "--target", TARGET]
        cargo_command("Windows cross-build", command, "cross-windows-build", env=env)
        identity["first_build"] = pe_identity(exe)
        save()
        cargo_command("Windows unchanged cross-build", command, "cross-windows-warm", env=env)
        identity["unchanged_build"] = pe_identity(exe)
        if identity["first_build"] != identity["unchanged_build"]:
            raise ValueError("Unchanged cross-build changed executable identity")
        if (digest(linux) if linux.is_file() else None) != linux_before:
            raise ValueError("Cross-build changed Linux executable")
        shutil.copyfile(exe, artifact)
        if pe_identity(artifact) != identity["unchanged_build"]:
            raise ValueError("Cross-build artifact copy differs")
        identity["status"] = "compiled"
        save()
        # Keep actual product compilation evidence even if separate test
        # compilation fails. The runtime job requires both artifacts.
        from .cross_tests import compile_tests
        compile_tests(target, checkout, exe, env)
        identity["test_harnesses_compiled"] = True
        save()
