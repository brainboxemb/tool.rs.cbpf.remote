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

    def case(identifier, expected, actual, passed, source, task):
        status = "PASS" if passed else ("FAIL" if actual else "NOT RUN / NO EVIDENCE")
        rows.append({"id": identifier, "expected": expected, "observed": actual,
                     "status": status, "evidence": source, "task": task})

    manifest = read("portable-manifest.json")
    tested = read("test-binary.json")
    case("APP-001", "The tested and independently relocated application have the same SHA256; the CLI ran with only the executable in its directory.",
         {"test_binary": tested, "relocated_binary": manifest},
         bool(tested.get("unchanged") and manifest.get("single_executable") and
              manifest.get("relocated_real_cad_verified") and tested.get("sha256") == manifest.get("sha256")),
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
         control, all(control.get(k) is True for k in ("wrong_token_refused", "closed_desktop_refused")) and
         control.get("independent_revision_before") is not None and
         control.get("independent_revision_before") == control.get("independent_revision_after") and
         tasks.get("control", {}).get("status") == "passed", "control-check.json", "control")
    model = read("model-check.json")
    case("CAD-002", "Actual CBPF Box: one closed body, volume 24000 mm³, exact independent measurement, no interpreter on PATH; invalid and unsupported source refused; previous documents unchanged.",
         model, model.get("measurement") == model.get("independent_measurement") and
         all(model.get(k) is True for k in ("no_system_python_path", "previous_documents_preserved",
             "invalid_source_refused", "unsupported_operation_refused", "new_tab_active")),
         "model-check.json", "control")

    primitives = read("primitive-check.json")
    for identifier, name, volume, low, high in (
        ("CAD-003", "centered_box", 24000, [-10,-15,-20], [10,15,20]),
        ("CAD-004", "absolute_sphere", 4000*math.pi/3, [-5,-4,0], [15,16,20]),
        ("CAD-005", "cylinder_z", 500*math.pi, [-5,-5,-10], [5,5,10]),
        ("CAD-006", "large_box", 24000, [-10,-15,-20], [10,15,20]),
    ):
        result = primitives.get(name, {})
        geometry = result.get("independent_measurement", {})
        bodies = geometry.get("bodies", [])
        body = bodies[0] if len(bodies) == 1 else {}
        bounds = body.get("bbox", {})
        def near(actual, expected, floor):
            return isinstance(actual, (float, int)) and abs(actual - expected) <= max(floor, 1e-6 * abs(expected))
        def coords(actual, expected):
            return isinstance(actual, list) and len(actual) == 3 and all(near(x,y,1e-6) for x,y in zip(actual,expected))
        valid = (geometry.get("body_count") == 1 and body.get("closed") is True and
                 near(body.get("volume_mm3"), volume, 1e-5) and
                 coords(bounds.get("min"), low) and coords(bounds.get("max"), high) and
                 result.get("measurement") == geometry and
                 all(result.get(k) is True for k in ("previous_documents_preserved", "source_file_unchanged", "new_tab_active")))
        case(identifier, f"{name}: one closed body; volume {volume:.9f} mm³; bounds {low} to {high} mm; exact independent measurement; source and earlier CAD documents unchanged.",
             result, valid, "primitive-check.json", "control")

    gui = read("gui-model-check.json")
    bodies = gui.get("independent_measurement", {}).get("bodies", [])
    volume = bodies[0].get("volume_mm3") if len(bodies) == 1 else None
    case("GUI-001", "Run the second unsaved editor tab, produce a closed 18000 mm³ Box and keep both dirty tabs, the original source file and prior CAD documents.",
         gui, gui.get("source_tabs") == 2 and gui.get("dirty_source_tabs") == 2 and
         all(gui.get(k) is True for k in ("background_source_preserved", "source_file_unchanged",
                                       "previous_documents_preserved", "new_tab_active")) and
         isinstance(volume, (int,float)) and abs(volume-18000) <= .001 and bodies[0].get("closed") is True,
         "gui-model-check.json", "control")
    smoke_path = root / "gui-out.txt"
    smoke = smoke_path.read_text(encoding="utf-8").strip() if smoke_path.is_file() else ""
    case("GUI-002", "Actual desktop window opens and handles the failed connection smoke check.",
         smoke, smoke.splitlines()[:1] == ["GUI smoke passed"], "gui-out.txt", "gui")
    workbench = read("workbench-check.json")
    case("UI-001", "Actual window renders all three diagnostics tabs, light and dark themes and collapsed dock; observed connection failure appears in Problems.",
         workbench, workbench.get("rendered_panels") == 7 and workbench.get("rendered_themes") == 3 and
         workbench.get("collapsed_rendered") is True and workbench.get("connection_problem_recorded") is True,
         "workbench-check.json", "gui")
    rows = gui.get("communication", [])
    case("UI-002", "Real GUI model run records its source and result in Output, and actual CAD exchange IDs, operation names, outcomes and durations in Communication.",
         {"output_verified":gui.get("workbench_output_verified"),"communication":rows} if gui else {},
         gui.get("workbench_output_verified") is True and gui.get("communication_verified") is True and
         0 < len(rows) <= 256 and all(set(row) == {"action_id","request_id","operation","status","duration_ms"} and row["status"] == "Success" for row in rows) and
         {row["operation"] for row in rows} >= {"solid.box","file.new","inspect.measure","document.activate"},
         "gui-model-check.json", "control")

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
    report = {"schema":1, "environment":plan, "executable":manifest, "cases":rows,
              "individual_rust_tests":individual, "tasks":tasks,
              "automated_acceptance": all(row["status"] == "PASS" for row in rows if row["task"] != "manual")
              and bool(individual) and not any(row["status"] == "FAIL" for row in individual)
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
