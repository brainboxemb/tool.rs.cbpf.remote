"""Run the selected build from the repository root."""

import argparse
import hashlib
from contextlib import ExitStack
import json
import os
import platform
import shutil
import subprocess
import sys
import time
from pathlib import Path

from cbpf_remote_build.build import EVIDENCE, build, measured, performance, record, target_directory, verify_reference
from cbpf_remote_verification.product import test
from cbpf_remote_verification.execution import execution, cbpf_source
from cbpf_remote_verification.package import transport
from .config import APP_DEPENDENT_TASKS, full_test_scope, matrix, read_config, resolve, track_tasks
from cbpf_remote_verification.control import control, control_settings, wasm_control
from .event import hosted_context
from cbpf_remote_verification.report import generate
from cbpf_remote_verification.wasm import validation as wasm_validation


def write_json(name, value):
    (EVIDENCE / name).write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def collect_standard_inventory(compiler: Path, binary: Path) -> None:
    # Only the Standard build owner imports the inventory collector.
    from cbpf_remote_verification.license_evidence import collect_license_evidence
    started = time.monotonic()
    try:
        collect_license_evidence(compiler, binary, EVIDENCE / "license-evidence", Path.cwd())
    except Exception:
        record("Standard license evidence", time.monotonic() - started, 1)
        raise
    record("Standard license evidence", time.monotonic() - started)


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
    # The performance task edits and rebuilds source. Complete the restored
    # build before testing the final executable, not after its tests.
    ordered = list(tasks)
    if "performance" in ordered and "build" in ordered:
        ordered.remove("performance")
        ordered.insert(ordered.index("build") + 1, "performance")
    for task in ordered:
        if (results["module_tests"]["status"] == "failed"
                or (task in APP_DEPENDENT_TASKS and results["build"]["status"] != "passed")
                or (task in ("test", "gui", "control") and results.get("performance", {}).get("status") == "failed")):
            results[task] = {"status": "blocked", "reason": "prerequisite failed"}
            on_result(results)
        else:
            run(task, runners[task])
    on_result(results)
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", action="store_true", help="Resolve scope without product commands")
    parser.add_argument("--ci", action="store_true", help="Resolve hosted scope and prepare test dependencies")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--tasks", help="Comma-separated local tasks")
    mode.add_argument("--full", action="store_true", help="Run all standard product tasks locally; use --tasks wasm separately")
    args = parser.parse_args()
    if args.ci and (args.tasks is not None or args.full):
        parser.error("Use workflow_dispatch for a hosted full run")
    EVIDENCE.mkdir(exist_ok=True)
    license_output = EVIDENCE / "license-evidence"
    # This directory is generated evidence, never input to a different build.
    if license_output.is_symlink():
        license_output.unlink()
    elif license_output.is_dir():
        shutil.rmtree(license_output)
    elif license_output.exists():
        raise ValueError("Unexpected license evidence output")
    for name in ("build-plan.json", "task-results.json", "timings.txt", "cargo-timing.html",
                 "cargo-tree.txt", "transport-cargo-tree.txt", "execution-cargo-tree.txt", "cbpf-source-cargo-tree.txt", "gui-out.txt", "gui-error.txt", "control-check.json", "box-check.json", "model-check.json", "mcp-connection-check.json", "gui-model-check.json", "gui-model-out.txt", "gui-model-error.txt",
                 "gui-parameter-check.json", "gui-parameter-out.txt", "gui-parameter-error.txt",
                 "desktop-error.log", "portable-manifest.json", "primitive-check.json",
                 "primitive-centered_box-observations.json", "primitive-absolute_sphere-observations.json",
                 "primitive-cylinder_z-observations.json", "primitive-large_box-observations.json",
                 "primitive-cut-observations.json", "primitive-join-observations.json", "primitive-intersect-observations.json",
                 "linked-booleans.json", "linked-representative-models.json", "representative-models.json",
                 "linked-imports.json", "linked-callbacks.json", "linked-recovery.json",
                 "wasm-identity.json", "wasm-validation.json", "wasm-epoch.json",
                 "wasm-execution-identity.json", "wasm-execution-probe.json", "wasm-real-cad.json", "solidcraft-scope.json",
                 "test-binary.json", "rust-test-output.txt", "TEST-REPORT.html", "TEST-RESULTS.json", "workbench-check.json", "final-binary.json", "project-check.json"):
        (EVIDENCE / name).unlink(missing_ok=True)
    (EVIDENCE / "timings.txt").write_text("", encoding="utf-8")
    if summary := os.getenv("GITHUB_STEP_SUMMARY"):
        with Path(summary).open("a", encoding="utf-8") as stream:
            stream.write("| Command | Seconds | Exit |\n| --- | ---: | ---: |\n")
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    branch = os.getenv("GITHUB_HEAD_REF") or os.getenv("GITHUB_REF_NAME") if args.ci else None
    if not branch:
        branch = subprocess.check_output(["git", "branch", "--show-current"], text=True).strip()
    target = os.getenv("GITHUB_BASE_REF", "") if args.ci else ""
    event, base, paths, manual_scope = hosted_context(head) if args.ci else ("local", None, None, None)
    plan = {
        "branch": branch, "checkout_sha": head, "target": target,
        "event": event, "base_sha": base, "changed_paths": paths,
        "platform": platform.platform(), "python": platform.python_version(),
        "initial_target_exists": (target_directory() / "debug/deps").exists(),
        "dependency_cache_hit": os.environ.get("CBPF_CI_CACHE_HIT", ""),
        "runner_image": {"os":os.environ.get("ImageOS",""),"version":os.environ.get("ImageVersion","")},
    }
    try:
        config = read_config(Path.cwd())
        resolved = resolve(Path.cwd(), config, branch, target, hosted=args.ci,
                           event=event, paths=paths, full=args.full, manual_scope=manual_scope,
                           explicit=args.tasks.split(",") if args.tasks is not None else None)
        tasks = resolved["tasks"]
        plan.update(resolved, modules=config["modules"], full_scope=full_test_scope(config["tasks"], tasks))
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
        "checkout_sha", "base_sha", "event", "branch", "target", "tasks", "platforms", "module_tests", "modules",
        "prepared_image", "manual_scope"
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
        track = os.getenv("CBPF_CI_TRACK", "")
        selected = [row for row in matrix(config, resolved) if row["platform"] == host and row["track"] == track]
        if len(selected) != 1 or os.getenv("CBPF_CI_IMAGE", "") != selected[0]["image"]:
            raise ValueError("Runner track or environment does not match the hosted plan")
    else:
        track = "secure-engine" if tasks == ["wasm"] else "standard"
    plan["requested_tasks"] = tasks
    tasks = track_tasks(tasks, track)
    plan.update(track=track, tasks=tasks, full_scope=full_test_scope(config["tasks"], tasks, track))
    write_json("build-plan.json", plan)
    print("Build track:", track, "| Tasks:", ", ".join(tasks) or "module tests", flush=True)
    binary = (target_directory() / "debug" /
              ("cbpf-remote.exe" if os.name == "nt" else "cbpf-remote")).resolve()
    dependencies = config["dependencies"]
    control_config = control_settings(dependencies["solidcraft"])

    def record_rustc():
        if "rustc" not in plan:
            plan["rustc"] = subprocess.check_output(["rustc", "--version"], text=True).strip()
            write_json("build-plan.json", plan)

    def compile_product():
        record_rustc()
        get_source()
        revision = verify_reference(Path.cwd(), dependencies["cbpf"]["revision"])
        os.environ["CBPF_REFERENCE_REVISION"] = revision
        build("performance" in tasks)
        if "performance" not in tasks:
            collect_standard_inventory(EVIDENCE / "build-compiler.json", binary)

    def verify_performance():
        performance()
        collect_standard_inventory(EVIDENCE / "restored-compiler.json", binary)

    def verify_transport():
        record_rustc()
        transport(args.ci)

    def verify_execution():
        record_rustc()
        execution(args.ci)

    # The pinned Git submodule is the same source used by the linked product and reference tests.
    resources = ExitStack()
    prepared_gui = None

    def get_source():
        source = Path("vendor/cbpf").resolve()
        expected = dependencies["cbpf"]["revision"]
        actual = subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip()
        if actual != expected or not (source / "src/cbpf/__init__.py").is_file():
            raise ValueError("Initialize the exact pinned CBPF submodule before building or testing")
        if subprocess.check_output(["git", "-C", str(source), "status", "--porcelain"], text=True).strip():
            raise ValueError("Pinned CBPF source is modified")
        return source

    def get_gui():
        nonlocal prepared_gui
        if prepared_gui is None:
            from cbpf_remote_verification.gui import gui_settings, prepare_gui
            settings = gui_settings(dependencies["mesa"])
            prepared_gui = resources.enter_context(prepare_gui(settings, binary, args.ci))
        return prepared_gui

    def verify_gui():
        from cbpf_remote_verification.gui import gui, gui_settings
        gui(gui_settings(dependencies["mesa"]), binary, args.ci, get_gui())

    def verify_cbpf_source():
        record_rustc()
        source = get_source()
        cbpf_source(dependencies["cbpf"], args.ci, source)

    def verify_wasm():
        record_rustc()
        source = get_source()
        wasm_validation(source, dependencies["cbpf"]["revision"])
        wasm_control(control_config, args.ci, source)

    runners = {
        "build": compile_product,
        "test": lambda: test(binary, args.ci),
        "transport": verify_transport,
        "execution": verify_execution,
        "cbpf-source": verify_cbpf_source,
        "gui": verify_gui,
        "control": lambda: control(control_config, binary, args.ci, get_source(),
                                   get_gui() if "gui" in tasks else None,
                                   rustpython_revision=dependencies["rustpython"]["revision"]),
        "wasm": verify_wasm,
        "performance": verify_performance,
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
    with resources:
        results = execute(tasks, config["tasks"], runners,
                          module_tests=unit if resolved["module_tests"] else None,
                          on_result=lambda value: write_json("task-results.json", value))
    if args.ci and os.getenv("CBPF_CI_IMAGE") and results["build"]["status"] == "passed":
        # Export the actual executable from the image target to the normal artifact path.
        exported = Path("target/debug") / binary.name
        exported.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(binary, exported)
    if {"test", "control"} <= set(tasks):
        if binary.is_file() and results["build"]["status"] == "passed":
            with binary.open("rb") as stream:
                write_json("final-binary.json", {"sha256": hashlib.file_digest(stream, "sha256").hexdigest()})
        report = generate(EVIDENCE, plan, results)
        if set(("build", "test", "transport", "execution", "cbpf-source", "gui", "control")) <= set(tasks) and not report["automated_acceptance"]:
            raise SystemExit(1)
    if any(result["status"] in ("failed", "blocked") for result in results.values()):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
