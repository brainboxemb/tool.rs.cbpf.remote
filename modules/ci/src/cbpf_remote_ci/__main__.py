"""Run the selected build from the repository root."""

import argparse
import json
import importlib
import os
import platform
import subprocess
import shutil
import sys
import time
from pathlib import Path

from cbpf_remote_build.build import EVIDENCE, build, measured, performance
from cbpf_remote_build.test_package import windows_test_package
from cbpf_remote_build.workspace import check as check_workspace, affected_packages, selected_test_command
from cbpf_remote_verification.product import test
from .config import matrix, read_config, resolve
from cbpf_remote_verification.control import control
from .event import hosted_context
from cbpf_remote_verification.gui import gui
from cbpf_remote_verification.runtime import runtime


def module_origins(root, require_source=False):
    """Report the actual imports and reject installed copies in hosted CI."""
    origins = {}
    root = Path(root).resolve()
    for name in ("ci", "build", "verification"):
        module = importlib.import_module("cbpf_remote_" + name)
        origin = Path(module.__file__).resolve()
        expected = root / "modules" / name / "src"
        if require_source and not origin.is_relative_to(expected):
            raise ValueError(f"{name} must run directly from checked-out source")
        origins[name] = origin.relative_to(root).as_posix() if origin.is_relative_to(root) else str(origin)
    return origins


def write_json(name, value):
    (EVIDENCE / name).write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def execute(tasks, all_tasks, runners, *, module_tests=None, on_result=lambda result: None):
    results = {task: {"status": "pending" if task in tasks else "skipped"} for task in all_tasks}
    results["module_tests"] = {"status": "pending" if module_tests else "skipped"}

    def run(name, action):
        started = time.monotonic()
        try:
            action()
            result = {"status": "passed"}
        except Exception as error:
            result = {"status": "failed", "error": str(error)}
            print(f"{name}: {error}", file=sys.stderr, flush=True)
        result["seconds"] = time.monotonic() - started
        results[name] = result
        on_result(results)

    if module_tests:
        run("module_tests", module_tests)
    for task in tasks:
        if (results["module_tests"]["status"] == "failed"
                or (task != "build" and results["build"]["status"] != "passed")
                or (task not in {"build", "performance"}
                    and results.get("performance", {}).get("status") == "failed")):
            results[task] = {"status": "blocked", "reason": "prerequisite failed"}
            on_result(results)
        else:
            run(task, runners[task])
    on_result(results)
    return results


def main():
    artifact_token = os.environ.pop("CBPF_ARTIFACT_TOKEN", None)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", action="store_true", help="Resolve scope without product commands")
    parser.add_argument("--ci", action="store_true", help="Resolve hosted scope and prepare test dependencies")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--tasks", help="Comma-separated local tasks")
    mode.add_argument("--full", action="store_true", help="Run all local tasks")
    args = parser.parse_args()
    if args.ci and (args.tasks is not None or args.full):
        parser.error("Use workflow_dispatch for a hosted full run")
    EVIDENCE.mkdir(exist_ok=True)
    for name in ("build-plan.json", "task-results.json", "timings.txt", "cargo-timing.html",
                 "cargo-tree.txt", "gui-out.txt", "gui-error.txt", "control-check.json", "box-check.json",
                 "desktop-error.log", "runtime-check.json", "runtime-guest.json", "runtime-cad-check.json", "windows-test.zip", "workspace-dependencies.json", "rebuild-check.json", "application-build.json"):
        (EVIDENCE / name).unlink(missing_ok=True)
    shutil.rmtree(EVIDENCE / "runtime-guest", ignore_errors=True)
    (EVIDENCE / "timings.txt").write_text("", encoding="utf-8")
    if summary := os.getenv("GITHUB_STEP_SUMMARY"):
        with Path(summary).open("a", encoding="utf-8") as stream:
            stream.write("| Command | Seconds | Exit |\n| --- | ---: | ---: |\n")
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    branch = os.getenv("GITHUB_HEAD_REF") or os.getenv("GITHUB_REF_NAME") if args.ci else None
    if not branch:
        branch = subprocess.check_output(["git", "branch", "--show-current"], text=True).strip()
    target = os.getenv("GITHUB_BASE_REF", "") if args.ci else ""
    event, base, paths = hosted_context(head) if args.ci else ("local", None, None)
    plan = {
        "branch": branch, "checkout_sha": head, "target": target,
        "event": event, "base_sha": base, "changed_paths": paths,
        "platform": platform.platform(), "python": platform.python_version(),
        "cargo_cache_hit": os.getenv("CBPF_CARGO_CACHE_HIT") or None,
        "cargo_incremental": os.getenv("CARGO_INCREMENTAL") or "profile default",
    }
    try:
        plan["python_module_origins"] = module_origins(Path.cwd(), require_source=args.ci)
        config = read_config(Path.cwd())
        resolved = resolve(Path.cwd(), config, branch, target, hosted=args.ci,
                           event=event, paths=paths, full=args.full,
                           explicit=args.tasks.split(",") if args.tasks is not None else None)
        tasks = resolved["tasks"]
        selected = dict(config["actions"]["build"]["configurations"][resolved["configuration"]])
        if "runtime" in tasks:
            selected["command"] = selected["reference_command"]
        plan.update(resolved, modules=config["modules"], full_scope=tasks == config["tasks"],
                    profile=selected["profile"], target_directory=selected["target_directory"],
                    initial_target_exists=Path("target", selected["target_directory"], "deps").exists())
    except Exception as error:
        plan.update(error=str(error))
        write_json("build-plan.json", plan)
        raise
    write_json("build-plan.json", plan)
    print(json.dumps(plan), flush=True)
    print("Selected actions:", ", ".join(tasks) or "none", flush=True)
    print("Selected platforms:", ", ".join(resolved["platforms"]) or "local host", flush=True)
    # Bind the runner's recomputed selection to the planner output. Host-specific
    # information (Python version, cache, platform) intentionally is not compared.
    binding = {key: plan[key] for key in (
        "checkout_sha", "base_sha", "event", "branch", "target", "tasks", "platforms", "module_tests", "modules", "configuration", "profile", "target_directory"
    )}
    if args.plan:
        runners = matrix(config, resolved)
        if output := os.getenv("GITHUB_OUTPUT"):
            with Path(output).open("a", encoding="utf-8") as stream:
                stream.write("matrix=" + json.dumps(runners, separators=(",", ":")) + "\n")
                stream.write("binding=" + json.dumps(binding, separators=(",", ":")) + "\n")
        if not tasks and not resolved["module_tests"]:
            execute([], config["tasks"], {}, on_result=lambda value: write_json("task-results.json", value))
        return
    if args.ci:
        expected = os.getenv("CBPF_CI_PLAN")
        host = "windows" if os.name == "nt" else "linux"
        if expected is None or json.loads(expected) != binding or host not in resolved["platforms"]:
            raise ValueError("Runner scope does not match the hosted plan")
    binary = Path("target", selected["target_directory"], "cbpf-remote.exe" if os.name == "nt" else "cbpf-remote").resolve()
    settings = config["actions"]

    def compile_product():
        metadata = check_workspace()
        packages = affected_packages(metadata, Path.cwd(), None if plan["full_scope"] else paths)
        selected["test_command"] = selected_test_command(selected["test_command"], packages)
        plan["test_packages"] = packages
        write_json("build-plan.json", plan)
        print("Selected Rust test packages:", ", ".join(packages), flush=True)
        build(selected, "performance" in tasks)
        plan["rustc"] = subprocess.check_output(["rustc", "--version"], text=True).strip()
        write_json("build-plan.json", plan)

    def desktop_check():
        if "runtime" in tasks and not (EVIDENCE / "runtime-check.json").is_file():
            raise ValueError("Runtime verification failed; model CAD check cannot run")
        control(settings["control"], binary, args.ci, "runtime" in tasks)

    def gui_check():
        if "runtime" in tasks and not (EVIDENCE / "runtime-check.json").is_file():
            raise ValueError("Runtime verification failed; model GUI check cannot run")
        gui(settings["gui"], binary, args.ci)

    runners = {
        "build": compile_product,
        "test": lambda: test(selected, binary, args.ci),
        "runtime": lambda: runtime(settings["runtime"], binary, args.ci, artifact_token),
        "gui": gui_check,
        "control": desktop_check,
        "performance": lambda: performance(selected),
    }
    def unit():
        failed = []
        for module in config["modules"]:
            try:
                measured(f"{module} module tests", [sys.executable, "-m", "unittest",
                         "discover", "-s", f"modules/{module}/tests"])
            except Exception:
                failed.append(module)
        if failed:
            raise RuntimeError("Module tests failed: " + ", ".join(failed))
    results = execute(tasks, config["tasks"], runners,
                      module_tests=unit if resolved["module_tests"] else None,
                      on_result=lambda value: write_json("task-results.json", value))
    if any(result["status"] in ("failed", "blocked") for result in results.values()):
        raise SystemExit(1)
    if os.name == "nt" and {"runtime", "gui", "control"}.issubset(tasks):
        windows_test_package(head, settings["runtime"], binary, selected["profile"])


if __name__ == "__main__":
    main()
