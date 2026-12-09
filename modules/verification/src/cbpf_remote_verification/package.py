"""Check a Rust library independently of the application."""

import subprocess

from cbpf_remote_build.build import EVIDENCE, measured
from .product import package_names


def verify_package(settings: dict, ci: bool, *, name: str, source: str, env=None) -> None:
    tree = subprocess.check_output(
        ["cargo", "tree", "--locked", "-p", settings["package"], "--prefix", "none",
         "--format", "{p}", "--edges", "normal,build"], text=True, encoding="utf-8"
    )
    (EVIDENCE / f"{name}-cargo-tree.txt").write_text(tree, encoding="utf-8")
    names = {package.split()[0] for package in package_names(tree)}
    if names != set(settings["allowed_packages"]):
        raise ValueError(f"Unexpected {name} dependency graph: {sorted(names)}")
    print(f"{name.capitalize()} package: {len(names)} packages", flush=True)
    measured(f"{name.capitalize()} package tests", settings["command"], env=env)
    if ci:
        subprocess.run(["git", "diff", "--exit-code", "--", "Cargo.lock", source], check=True)
