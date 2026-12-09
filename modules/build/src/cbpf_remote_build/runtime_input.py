"""Acquire an exact Runtime guest using upstream evidence or its pinned build."""

from dataclasses import dataclass
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
import zipfile

from .build import measured

MAX_GUEST = 64 * 1024 * 1024
MAX_ARCHIVE = 128 * 1024 * 1024
GUEST = "forge_unified.wasm"
MANIFEST = "unified-guest.json"


@dataclass(frozen=True)
class Guest:
    directory: Path
    sha256: str
    origin: str


def digest(data):
    return hashlib.sha256(data).hexdigest()


def verified(directory, settings, origin, *, exact=True):
    manifest = json.loads((directory / MANIFEST).read_text(encoding="utf-8"))
    identity = manifest["identity"]
    path = directory / GUEST
    if not path.is_file() or not 0 < path.stat().st_size <= MAX_GUEST:
        raise ValueError("Invalid Runtime guest file size")
    sha = digest(path.read_bytes())
    if (manifest["schema"] != 1 or manifest["guest"] != GUEST
            or identity["runtime_revision"] != settings["revision"]
            or identity["forge_revision"] != settings["cbpf_revision"]
            or identity["abi"] != settings["abi"]
            or manifest["lock_sha256"] != settings["upstream_lock_sha256"]
            or identity["sha256"] != sha
            or (exact and sha != settings["guest_sha256"])):
        raise ValueError("Runtime guest identity does not match the required input")
    return Guest(directory, sha, origin)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def read_limited(response, maximum):
    data = response.read(maximum + 1)
    if len(data) > maximum:
        raise ValueError("Runtime archive exceeds size limit")
    return data


def download_archive(settings, token):
    """Use the official endpoint; never send the token to the storage host."""
    if not token:
        return None
    endpoint = (f"https://api.github.com/repos/{settings['repository']}"
                f"/actions/artifacts/{settings['artifact']}/zip")
    request = urllib.request.Request(endpoint, headers={
        "Authorization": "Bearer " + token,
        "Accept": "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "cbpf-remote-verification",
    })
    try:
        with urllib.request.build_opener(NoRedirect()).open(request, timeout=60) as response:
            return read_limited(response, MAX_ARCHIVE)
    except urllib.error.HTTPError as error:
        status = error.code
        location = error.headers.get("Location")
        error.close()
        if status in (401, 403, 404, 410):
            print(f"Upstream artifact unavailable (HTTP {status}); use pinned source qualification", flush=True)
            return None
        if status not in (301, 302, 303, 307, 308) or not location:
            raise RuntimeError(f"Upstream artifact request failed (HTTP {status})") from None
    except OSError:
        raise RuntimeError("Upstream artifact request failed") from None
    url = urllib.parse.urlsplit(location)
    if url.scheme != "https" or not url.hostname or url.username or url.password:
        raise ValueError("Invalid artifact storage redirect")
    try:
        # Construct a new request without the API authorization header.
        with urllib.request.urlopen(location, timeout=120) as response:
            return read_limited(response, MAX_ARCHIVE)
    except OSError:
        raise RuntimeError("Upstream artifact storage download failed") from None


def unpack_archive(data, directory, settings):
    if digest(data) != settings["archive_sha256"]:
        raise ValueError("Upstream archive SHA-256 mismatch")
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for name, limit in ((GUEST, MAX_GUEST), (MANIFEST, 64 * 1024), ("Cargo.lock", 2 * 1024 * 1024)):
            if archive.namelist().count(name) != 1 or archive.getinfo(name).file_size > limit:
                raise ValueError(f"Invalid upstream archive member: {name}")
        if digest(archive.read("Cargo.lock")) != settings["upstream_lock_sha256"]:
            raise ValueError("Upstream archive lock SHA-256 mismatch")
        directory.mkdir()
        for name in (GUEST, MANIFEST):
            (directory / name).write_bytes(archive.read(name))
    return verified(directory, settings, "qualified upstream Actions artifact")


def rebuild(root, settings):
    """Reuse the pinned upstream qualification; do not copy its guest builder."""
    checkout = root / "upstream"
    env = dict(os.environ)
    env.pop("CBPF_ARTIFACT_TOKEN", None)
    env.pop("CARGO_TARGET_DIR", None)
    url = f"https://github.com/{settings['repository']}.git"
    measured("Runtime source checkout", ["git", "clone", "--filter=blob:none", "--no-checkout", url, str(checkout)],
             timeout=180, env=env)
    measured("Runtime revision checkout", ["git", "checkout", "--detach", settings["revision"]],
             cwd=checkout, timeout=120, env=env)
    rev = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=checkout, env=env, text=True).strip()
    if rev != settings["revision"] or digest((checkout / "Cargo.lock").read_bytes()) != settings["upstream_lock_sha256"]:
        raise ValueError("Pinned Runtime source or lock mismatch")
    # Use the upstream packages from this checkout, not a second local controller.
    env["PYTHONPATH"] = os.pathsep.join(str(checkout / "modules" / name / "src")
                                     for name in ("ci", "build", "verification", "release"))
    measured("Runtime source preparation",
             [sys.executable, "-m", "buildctl", "--action", "prepare-forge"],
             cwd=checkout, env=env, timeout=600)
    measured("Runtime upstream unified qualification",
             [sys.executable, "-m", "buildctl.project_validation", "--unified"],
             cwd=checkout, env=env, timeout=2400)
    if digest((checkout / "Cargo.lock").read_bytes()) != settings["upstream_lock_sha256"]:
        raise ValueError("Upstream qualification changed the lock")
    # The upstream qualification builds and tests the actual bytes at this path.
    return verified(checkout / "build", settings, "pinned source; upstream unified qualification passed", exact=False)


def acquire(root, settings, ci, token=None):
    if directory := os.getenv("CBPF_RUNTIME_GUEST_DIR"):
        return verified(Path(directory).resolve(), settings, "explicit qualified local guest")
    if not ci:
        raise ValueError("Set CBPF_RUNTIME_GUEST_DIR to the previously qualified guest directory")
    data = download_archive(settings, token)
    if data is not None:
        return unpack_archive(data, root / "artifact", settings)
    return rebuild(root, settings)


def retain(guest, destination):
    destination.mkdir(exist_ok=True)
    for name in (GUEST, MANIFEST):
        shutil.copyfile(guest.directory / name, destination / name)
