"""Read the permanent build configuration and optional branch override."""

from pathlib import Path
import yaml


def read_config(root: Path, stable: bool = False) -> tuple[dict, list[str]]:
    config = yaml.safe_load((root / "ci.yml").read_text(encoding="utf-8"))
    if config["schema"] != 1:
        raise ValueError("Unsupported CI schema")
    profile = config["default_profile"]
    override = root / "build.yml"
    if override.exists() and not stable:
        selection = yaml.safe_load(override.read_text(encoding="utf-8"))
        if selection.get("schema") != 1 or set(selection) != {"schema", "profile"}:
            raise ValueError("build.yml may only select a profile")
        profile = selection["profile"]
    if profile not in config["profiles"]:
        raise ValueError(f"Unknown build profile: {profile}")
    actions = config["profiles"][profile]
    if not actions or any(action not in {"build", "test", "gui"} for action in actions):
        raise ValueError("Invalid action selection")
    return config, actions
