"""Run the selected build from the repository root."""

import argparse
import os
from pathlib import Path

from .build import EVIDENCE, build, test
from .config import read_config
from .verification import gui


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ci", action="store_true", help="Prepare hosted GUI test dependencies")
    args = parser.parse_args()
    stable = "main" in (os.getenv("GITHUB_REF_NAME"), os.getenv("GITHUB_BASE_REF"))
    config, actions = read_config(Path.cwd(), stable)
    binary = Path("target/debug", "cbpf-remote.exe" if os.name == "nt" else "cbpf-remote").resolve()
    EVIDENCE.mkdir(exist_ok=True)
    (EVIDENCE / "timings.txt").write_text("", encoding="utf-8")
    if summary := os.getenv("GITHUB_STEP_SUMMARY"):
        with Path(summary).open("a", encoding="utf-8") as stream:
            stream.write("| Command | Seconds | Exit |\n| --- | ---: | ---: |\n")
    print("Selected actions:", ", ".join(actions), flush=True)
    for action in actions:
        settings = config["actions"][action]
        if action == "build":
            build(settings)
        elif action == "test":
            test(settings, binary, args.ci)
        elif action == "gui":
            gui(settings, binary, args.ci)


if __name__ == "__main__":
    main()
