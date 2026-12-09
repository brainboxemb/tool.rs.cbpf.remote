"""Publish the Remote dependency image with standard OCI zstd compression."""

import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from .build import EVIDENCE, measured

REPOSITORY = "ghcr.io/brainboxemb/cbpf-remote-build"
BUILDER = "cbpf-build-environment"


def build_command(sha: str, metadata: Path) -> list[str]:
    if not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise ValueError("Expected the exact environment checkout SHA")
    tag = f"{REPOSITORY}:candidate-{sha}"
    return [
        "docker", "buildx", "build", "--builder", BUILDER, "--platform", "linux/amd64",
        "-f", "containers/build/Dockerfile",
        "--output", f"type=image,name={tag},push=true,compression=zstd,"
                    "compression-level=10,force-compression=true,oci-mediatypes=true",
        "--metadata-file", str(metadata), ".",
    ]


def published_reference(metadata: dict) -> str:
    digest = metadata.get("containerimage.digest", "")
    if not isinstance(digest, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest):
        raise ValueError("Buildx did not return an immutable image digest")
    return f"{REPOSITORY}@{digest}"


def main():
    sha = os.environ["GITHUB_SHA"]
    EVIDENCE.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as directory:
        metadata = Path(directory) / "buildx.json"
        command = build_command(sha, metadata)
        subprocess.run(["docker", "buildx", "create", "--name", BUILDER,
                        "--driver", "docker-container"], check=True)
        try:
            measured("Build and publish environment", command)
            reference = published_reference(json.loads(metadata.read_text(encoding="utf-8")))
        finally:
            subprocess.run(["docker", "buildx", "rm", BUILDER], check=False)
    print("Published candidate:", reference, flush=True)
    if output := os.environ.get("GITHUB_OUTPUT"):
        with Path(output).open("a", encoding="utf-8") as stream:
            stream.write(f"image={reference}\n")


if __name__ == "__main__":
    main()
