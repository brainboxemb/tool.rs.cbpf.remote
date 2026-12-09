"""Executable-specific acceptance results from actual test evidence."""

import html
import json
import math
from pathlib import Path
import re


def generate(root: Path, plan: dict, tasks: dict) -> dict:
    def read(name):
        path = root / name
        return json.loads(path.read_text(encoding="utf-8")) if path.is_file() else {}

    rows = []

    def near(actual, expected, tolerance):
        return isinstance(actual, (float, int)) and not isinstance(actual, bool) and math.isfinite(actual) and abs(actual - expected) <= tolerance

    def geometry_matches(observed, volume, low, high, volume_floor, bounds_floor, relative=0):
        geometry = observed.get("independent_measurement", {})
        bodies = geometry.get("bodies", [])
        body = bodies[0] if len(bodies) == 1 else {}
        bounds = body.get("bbox", {})
        def coords(actual, expected):
            return isinstance(actual, list) and len(actual) == 3 and all(
                near(x, y, max(bounds_floor, relative * abs(y))) for x, y in zip(actual, expected))
        return (geometry.get("body_count") == 1 and body.get("closed") is True
                and near(body.get("volume_mm3"), volume, max(volume_floor, relative * abs(volume)))
                and coords(bounds.get("min"), low) and coords(bounds.get("max"), high)
                and observed.get("measurement") == geometry
                and observed.get("native_calls") == 1
                and observed.get("design", {}).get("bodies") == [body.get("name")]
                and observed.get("design", {}).get("backend") == "solidcraft")

    def case(identifier, expected, actual, passed, source, task):
        status = "PASS" if passed else ("FAIL" if actual else "NOT RUN / NO EVIDENCE")
        rows.append({"id": identifier, "expected": expected, "observed": actual,
                     "status": status, "evidence": source, "task": task})

    manifest = read("portable-manifest.json")
    tested = read("test-binary.json")
    case("APP-001", "The tested and independently relocated application have the same SHA256; the CLI ran with only the executable in its directory.",
         {"test_binary": tested, "relocated_binary": manifest},
         bool(tested.get("unchanged") and manifest.get("single_executable") and
              manifest.get("relocated_real_cad_verified") and manifest.get("relocated_gui_verified") and
              re.fullmatch(r"[0-9a-f]{64}", manifest.get("sha256", "")) and
              tested.get("sha256") == manifest.get("sha256") == manifest.get("gui_executable_sha256")),
         "portable-manifest.json", "control")

    imports = read("linked-imports.json")
    case("PY-001", "Frozen CBPF and standard library imports; complete Box ModelIR matches the pinned reference.",
         imports, all(imports.get(k) is True for k in ("cbpf_frozen", "stdlib_frozen", "ir_equal")),
         "linked-imports.json", "test")

    callbacks = read("linked-callbacks.json")
    for identifier, name in (("PY-002", "absolute_box"), ("PY-003", "absolute_sphere"),
                             ("PY-004", "cylinder_z"), ("PY-005", "large_box")):
        observed = callbacks.get(name, {})
        valid = observed.get("reference_equal") is True and observed.get("calls") == 1
        if name == "large_box":
            valid = valid and 32768 < observed.get("source_bytes", 0) <= 131072
        case(identifier, f"{name}: exact pinned native callback and result; one call.", observed, valid,
             "linked-callbacks.json", "test")
    over = callbacks.get("oversize", {})
    case("PY-006", "Source above 128 KiB is refused before CAD.", over,
         over.get("kind") == "InvalidInput" and over.get("limit_bytes") == 131072,
         "linked-callbacks.json", "test")

    recovery = read("linked-recovery.json")
    case("PY-007", "Invalid Python source produces Runtime; native refusal produces CallbackRejected.",
         {k: recovery[k] for k in ("invalid", "refusal") if k in recovery},
         recovery.get("invalid") == "Runtime" and recovery.get("refusal") == "CallbackRejected",
         "linked-recovery.json", "test")
    case("PY-008", "Observe entry into an infinite loop; stop within the 8 s deadline plus at most 4 s overhead; next actual CBPF run matches the reference.",
         recovery, recovery.get("loop_started") is True and recovery.get("timeout") == "Timeout" and
         recovery.get("timeout_ms", math.inf) < 12000 and recovery.get("recovery", {}).get("reference_equal") is True,
         "linked-recovery.json", "test")

    control = read("control-check.json")
    case("CAD-001", "Automatic local discovery and authenticated desktop check; wrong token and closed desktop rejected.",
         control, all(control.get(k) is True for k in ("automatic_discovery_verified", "wrong_token_refused", "closed_desktop_refused", "original_geometry_preserved")) and
         control.get("independent_revision_before") is not None and
         control.get("independent_revision_before") == control.get("independent_revision_after") and
         tasks.get("control", {}).get("status") == "passed", "control-check.json", "control")
    model = read("model-check.json")
    case("CAD-002", "Actual CBPF Box: one closed body, volume 24000 mm³, exact independent measurement, no interpreter on PATH; invalid and unsupported source refused; previous documents unchanged.",
         model, geometry_matches(model, 24000, [-30,-20,20], [30,20,30], .001, .001) and
         all(model.get(k) is True for k in ("no_system_python_path", "previous_documents_preserved",
             "source_file_unchanged", "invalid_source_refused", "unsupported_operation_refused", "new_tab_active")),
         "model-check.json", "control")

    primitives = read("primitive-check.json")
    for identifier, name, volume, low, high in (
        ("CAD-003", "centered_box", 24000, [-10,-15,-20], [10,15,20]),
        ("CAD-004", "absolute_sphere", 4000*math.pi/3, [-5,-4,0], [15,16,20]),
        ("CAD-005", "cylinder_z", 500*math.pi, [-5,-5,-10], [5,5,10]),
        ("CAD-006", "large_box", 24000, [-10,-15,-20], [10,15,20]),
    ):
        result = primitives.get(name, {})
        valid = (geometry_matches(result, volume, low, high, 1e-5, 1e-6, 1e-6) and
                 all(result.get(k) is True for k in ("previous_documents_preserved", "source_file_unchanged", "new_tab_active")))
        case(identifier, f"{name}: one closed body; volume {volume:.9f} mm³; bounds {low} to {high} mm; exact independent measurement; source and earlier CAD documents unchanged.",
             result, valid, "primitive-check.json", "control")

    gui = read("gui-model-check.json")
    case("GUI-001", "Run the second unsaved editor tab, produce a closed 18000 mm³ Box and keep both dirty tabs, the original source file and prior CAD documents.",
         gui, gui.get("source_tabs") == 2 and gui.get("dirty_source_tabs") == 2 and
         all(gui.get(k) is True for k in ("background_source_preserved", "source_file_unchanged",
                                       "previous_documents_preserved", "new_tab_active")) and
         geometry_matches(gui, 18000, [-22.5,-20,20], [22.5,20,30], .001, .001),
         "gui-model-check.json", "control")
    smoke_path = root / "gui-out.txt"
    smoke = smoke_path.read_text(encoding="utf-8").strip() if smoke_path.is_file() else ""
    case("GUI-002", "Actual desktop window opens and handles the failed connection smoke check.",
         smoke, smoke == "GUI smoke passed", "gui-out.txt", "gui")

    rust_log = root / "rust-test-output.txt"
    individual = []
    if rust_log.is_file():
        for name, result in re.findall(r"^test (\S+) \.\.\. (ok|FAILED|ignored).*?$",
                                       rust_log.read_text(encoding="utf-8", errors="replace"), re.MULTILINE):
            individual.append({"name": name, "status": {"ok":"PASS", "FAILED":"FAIL", "ignored":"SKIP"}[result]})
    for identifier, expected in (("MAN-001", "Native Windows Open and Save dialogs: manual interaction."),
                                 ("MAN-002", "Compare the workbench appearance and normal interaction with the established Remote interface.")):
        rows.append({"id":identifier, "expected":expected, "observed":"Not manually tested",
                     "status":"SKIP", "evidence":"", "task":"manual"})
    required_tests = {"linked_frozen_imports_and_model_ir",
                      "linked_box_sphere_cylinder_and_large_source",
                      "linked_refusal_timeout_and_recovery"}
    passed_tests = {row["name"] for row in individual if row["status"] == "PASS"}
    report = {"schema":1, "environment":plan, "executable":manifest, "cases":rows,
              "individual_rust_tests":individual, "tasks":tasks,
              "automated_acceptance": all(row["status"] == "PASS" for row in rows if row["task"] != "manual")
              and required_tests <= passed_tests and not any(row["status"] == "FAIL" for row in individual)
              and all(tasks.get(k, {}).get("status") == "passed" for k in
                      ("build","test","transport","execution","cbpf-source","gui","control"))}
    (root / "TEST-RESULTS.json").write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")
    escape = html.escape
    def pretty(value):
        return escape(json.dumps(value, indent=2, ensure_ascii=False))
    page = ["<!doctype html><html lang='en'><meta charset='utf-8'><title>CBPF Remote test report</title>",
            "<style>body{font:15px system-ui;max-width:1200px;margin:2rem auto;padding:0 1rem}"
            "table{border-collapse:collapse;width:100%}td,th{border:1px solid #bbb;padding:.6rem;vertical-align:top}"
            "th{text-align:left;background:#eee}pre{white-space:pre-wrap;overflow-wrap:anywhere;max-height:24em;overflow:auto}"
            "h1,h2{color:#24364b}.PASS{color:#17643a}.FAIL{color:#a32222}</style>",
            "<h1>CBPF Remote — executable acceptance test report</h1>",
            f"<p>Automated acceptance on this platform: <strong>{'PASS' if report['automated_acceptance'] else 'INCOMPLETE / FAIL'}</strong>. Manual acceptance is separate.</p>",
            "<h2>Executable and environment</h2><pre>"+pretty({"executable":manifest,"environment":plan})+"</pre>",
            "<h2>Acceptance cases</h2><table><tr><th>ID</th><th>Expected result</th><th>Observed result</th><th>Status / evidence</th></tr>"]
    for row in rows:
        source = row["evidence"]
        link = f"<br><a href='{escape(source, quote=True)}'>{escape(source)}</a>" if source else ""
        page.append(f"<tr><td>{escape(row['id'])}</td><td>{escape(row['expected'])}</td>"
                    f"<td><details><summary>Observed values</summary><pre>{pretty(row['observed'])}</pre></details></td>"
                    f"<td class='{escape(row['status'])}'>{escape(row['status'])}{link}</td></tr>")
    page.append("</table><h2>Individual Rust test outcomes</h2><p><a href='rust-test-output.txt'>Raw test log</a></p><table><tr><th>Test name</th><th>Status</th></tr>")
    for row in individual:
        page.append(f"<tr><td>{escape(row['name'])}</td><td>{escape(row['status'])}</td></tr>")
    page.append("</table><h2>Task results</h2><pre>"+pretty(tasks)+"</pre></html>")
    (root / "TEST-REPORT.html").write_text("\n".join(page), encoding="utf-8")
    return report
