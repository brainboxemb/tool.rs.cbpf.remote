"""Run the selected build from the repository root."""

import argparse
import json
import os
import subprocess
from pathlib import Path

from .build import EVIDENCE, build, test
from .config import read_config
from .control import control
from .verification import gui


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ci", action="store_true", help="Prepare hosted GUI test dependencies")
    args = parser.parse_args()
    branch = os.getenv("GITHUB_HEAD_REF") or os.getenv("GITHUB_REF_NAME")
    if not branch:
        branch = subprocess.check_output(["git", "branch", "--show-current"], text=True).strip()
    config, actions = read_config(Path.cwd(), branch, os.getenv("GITHUB_BASE_REF", ""))
    binary = Path("target/debug", "cbpf-remote.exe" if os.name == "nt" else "cbpf-remote").resolve()
    EVIDENCE.mkdir(exist_ok=True)
    plan = {
        "branch": branch,
        "checkout_sha": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        "modules": config["modules"],
        "tasks": actions,
        "full_scope": actions == config["tasks"],
    }
    (EVIDENCE / "build-plan.json").write_text(json.dumps(plan, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(plan), flush=True)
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
        elif action == "control":
            control(settings, binary, args.ci)


if __name__ == "__main__":
    main()
