"""Executable-specific acceptance results from actual test evidence."""

import html
import json
import math
from .palette import differences, EXPECTED_PALETTES
from pathlib import Path
import re


def observed_summary(identifier, observed):
    """Show the measured result in the table, with raw evidence separately linked."""
    if not observed:
        return "No observation recorded."
    if identifier == "APP-001":
        manifest = observed.get("relocated_binary", {})
        if not manifest:
            return "Relocation evidence is missing."
        return (f"{manifest.get('file', '?')}: {manifest.get('size_bytes', '?')} bytes. "
                f"Standalone CAD: {manifest.get('relocated_real_cad_verified', '?')}; "
                f"GUI copy verified: {manifest.get('relocated_gui_verified', '?')}. "
                f"SHA256: {manifest.get('sha256', '?')}")
    if identifier == "PY-001":
        return (f"Frozen CBPF: {observed.get('cbpf_frozen', '?')}; frozen stdlib: "
                f"{observed.get('stdlib_frozen', '?')}; reference IR equal: {observed.get('ir_equal', '?')}; "
                f"elapsed: {observed.get('elapsed_ms', '?')} ms.")
    if identifier in ("PY-002", "PY-003", "PY-004", "PY-005"):
        return (f"{observed.get('calls', '?')} callback(s); {observed.get('source_bytes', '?')} source bytes; "
                f"reference equal: {observed.get('reference_equal', '?')}; "
                f"elapsed: {observed.get('elapsed_ms', '?')} ms.")
    if identifier == "PY-006":
        return f"Failure: {observed.get('kind', '?')}; byte limit: {observed.get('limit_bytes', '?')}."
    if identifier == "PY-007":
        return f"Invalid source: {observed.get('invalid', '?')}; denied callback: {observed.get('refusal', '?')}."
    if identifier == "PY-008":
        return (f"Loop entered: {observed.get('loop_started', '?')}; "
                f"{observed.get('timeout', '?')} after {observed.get('timeout_ms', '?')} ms; "
                f"recovery reference equal: {observed.get('recovery', {}).get('reference_equal', '?')}.")
    if identifier == "CAD-001":
        return (f"Discovery: {observed.get('automatic_discovery_verified', '?')}; wrong token refused: "
                f"{observed.get('wrong_token_refused', '?')}; closed host refused: "
                f"{observed.get('closed_desktop_refused', '?')}; previous geometry preserved: "
                f"{observed.get('original_geometry_preserved', '?')}.")
    if identifier == "CAD-012":
        return "; ".join(f"{name}: {row.get('native_calls', '?')} callbacks; "
                         f"{(row.get('independent_measurement', {}).get('bodies') or [{}])[0].get('volume_mm3', '?')} mm³; "
                         f"original state preserved: {row.get('original_local_state_preserved', '?')}"
                         for name, row in observed.items())
    if identifier.startswith("CAD-") or identifier == "GUI-001":
        geometry = observed.get("independent_measurement", {})
        bodies = geometry.get("bodies", [])
        body = bodies[0] if len(bodies) == 1 else {}
        bounds = body.get("bbox", {})
        result = (f"{geometry.get('body_count', '?')} body; closed: {body.get('closed', '?')}; "
                  f"volume: {body.get('volume_mm3', '?')} mm³; "
                  f"bounds: {bounds.get('min', '?')} to {bounds.get('max', '?')} mm; "
                  f"independent measurement equal: {observed.get('measurement') == geometry}; "
                  f"previous documents preserved: {observed.get('previous_documents_preserved', '?')}; "
                  f"source unchanged: {observed.get('source_file_unchanged', '?')}; "
                  f"run: {observed.get('total_ms', '?')} ms.")
        if identifier == "GUI-001":
            result += (f" Tabs: {observed.get('source_tabs', '?')}; dirty: "
                       f"{observed.get('dirty_source_tabs', '?')}; background preserved: "
                       f"{observed.get('background_source_preserved', '?')}.")
        return result
    if identifier == "UI-001":
        return (f"Panels: {observed.get('rendered_panels')}/7; themes: {observed.get('rendered_themes')}/3; "
                f"collapsed dock: {observed.get('collapsed_rendered')}; connection problem: {observed.get('connection_problem_recorded')}.")
    if identifier == "UI-004":
        errors = differences(observed)
        return "; ".join(errors) if errors else "All 40 observed style roles match the qualified dark and light palettes."
    if identifier == "UI-005":
        return (f"Source tabs: {observed.get('source_tabs')}; dirty: {observed.get('dirty_tabs')}; "
                f"project saved: {observed.get('project_saved')}; unsupported Run refused: {observed.get('project_run_refused')}; "
                f"refresh verified: {observed.get('refresh_verified')}; inventory preserved after failed scan: {observed.get('failed_scan_preserved')}; source files unchanged: {observed.get('source_files_unchanged')}.")
    if identifier == "UI-003":
        return f"GUI copy/cut/paste: {observed.get('clipboard_round_trip')}; independent Windows clipboard: {observed.get('clipboard_external_verified')}."
    if identifier == "UI-002":
        return f"Output verified: {observed.get('output_verified')}; {len(observed.get('communication', []))} recorded exchanges."
    return str(observed)


def requirement(identifier):
    if identifier == "APP-002":
        return "I045b"
    if identifier in ("SEC-001", "SEC-002"):
        return "I043 / I051"
    if identifier in ("UI-006", "UI-007"):
        return "I031"
    if identifier == "UI-008":
        return "I032"
    if identifier == "UI-017":
        return "I041"
    if identifier == "UI-016":
        return "I039"
    if identifier in ("UI-014", "UI-015"):
        return "I038"
    if identifier == "UI-013":
        return "I037"
    if identifier == "UI-012":
        return "I036"
    if identifier in ("UI-011", "MAN-005"):
        return "I035"
    if identifier == "UI-010":
        return "I034"
    if identifier == "UI-009":
        return "I033"
    if identifier == "CAD-012":
        return "I030s"
    if identifier in ("PY-010", "CAD-010", "CAD-011"):
        return "I030r"
    if identifier in ("PY-009", "CAD-007", "CAD-008", "CAD-009"):
        return "I030"
    if identifier in ("CAD-003", "CAD-004", "CAD-005"):
        return "I018 / I026"
    if identifier in ("PY-005", "PY-006", "CAD-006"):
        return "I025 / I026"
    if identifier in ("UI-005", "MAN-004"):
        return "I029"
    if identifier.startswith("UI-"):
        return "I028"
    if identifier == "GUI-001":
        return "I024 / I026"
    return "I026"


def generate(root: Path, plan: dict, tasks: dict) -> dict:
    def read(name):
        path = root / name
        return json.loads(path.read_text(encoding="utf-8")) if path.is_file() else {}

    rows = []

    def near(actual, expected, tolerance):
        return isinstance(actual, (float, int)) and not isinstance(actual, bool) and math.isfinite(actual) and abs(actual - expected) <= tolerance

    def geometry_matches(observed, volume, low, high, volume_floor, bounds_floor, relative=0, calls=1):
        geometry = observed.get("independent_measurement", {})
        bodies = geometry.get("bodies", [])
        body = bodies[0] if len(bodies) == 1 else {}
        bounds = body.get("bbox", {})
        def coords(actual, expected):
            return isinstance(actual, list) and len(actual) == 3 and all(
                near(x, y, max(bounds_floor, relative * abs(y))) for x, y in zip(actual, expected))
        return (observed.get("execution_engine") == "wasm" and geometry.get("body_count") == 1 and body.get("closed") is True
                and near(body.get("volume_mm3"), volume, max(volume_floor, relative * abs(volume)))
                and coords(bounds.get("min"), low) and coords(bounds.get("max"), high)
                and observed.get("measurement") == geometry
                and observed.get("native_calls") == calls
                and observed.get("design", {}).get("bodies") == [body.get("name")]
                and observed.get("design", {}).get("backend") == "solidcraft")

    def case(identifier, expected, actual, passed, source, task):
        present = bool(actual)
        if identifier == "APP-001":
            present = bool(actual.get("test_binary") or actual.get("relocated_binary"))
        status = "PASS" if passed else ("FAIL" if present else "NOT RUN / NO EVIDENCE")
        rows.append({"id": identifier, "requirement": requirement(identifier),
                     "expected": expected, "observed": actual,
                     "summary": observed_summary(identifier, actual),
                     "status": status, "evidence": source, "task": task})

    manifest = read("portable-manifest.json")
    tested = read("test-binary.json")
    final = read("final-binary.json")
    case("APP-001", "The tested and independently relocated application have the same SHA256; the CLI ran with only the executable in its directory.",
         {"test_binary": tested, "relocated_binary": manifest, "final_binary": final},
         bool(tested.get("unchanged") and manifest.get("single_executable") and
              manifest.get("relocated_real_cad_verified") and manifest.get("relocated_gui_verified") and
              re.fullmatch(r"[0-9a-f]{64}", manifest.get("sha256", "")) and
              tested.get("sha256") == manifest.get("sha256") == manifest.get("gui_executable_sha256") == final.get("sha256")),
         "portable-manifest.json", "control")

    embedded = read("embedded-guest.json")
    guest_identity = read("wasm-execution-identity.json")
    guest_digest = embedded.get("sha256", "")
    case("APP-002", "Exact WASM guest bytes are embedded in the tested executable; relocated local model validation succeeds without CAD or a guest file.",
         embedded, bool(embedded.get("embedded_bytes_verified") is True
                        and isinstance(guest_digest, str) and re.fullmatch(r"[0-9a-f]{64}", guest_digest)
                        and embedded.get("binary_sha256") == tested.get("sha256") == final.get("sha256")
                        and embedded.get("relocated_validation") == {"status": "valid", "diagnostic": None, "cad_executed": False}
                        and (tasks.get("cbpf-source", {}).get("status") != "passed"
                             or guest_identity.get("sha256") == guest_digest)),
         "embedded-guest.json", "test")

    imports = read("linked-imports.json")
    case("PY-001", "Frozen CBPF and standard library imports; complete Box ModelIR matches the pinned reference.",
         imports, imports.get("execution_engine") == "wasm" and all(imports.get(k) is True for k in ("cbpf_frozen", "stdlib_frozen", "ir_equal")),
         "linked-imports.json", "test")

    callbacks = read("linked-callbacks.json")
    for identifier, name in (("PY-002", "absolute_box"), ("PY-003", "absolute_sphere"),
                             ("PY-004", "cylinder_z"), ("PY-005", "large_box")):
        observed = callbacks.get(name, {})
        valid = observed.get("execution_engine") == "wasm" and observed.get("reference_equal") is True and observed.get("calls") == 1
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
    case("PY-008", "Observe entry into an infinite loop inside the guest; interrupt by fuel or the 15 s deadline plus at most 3 s overhead; next actual CBPF run matches the reference.",
         recovery, recovery.get("loop_started") is True and recovery.get("timeout") in ("OutOfFuel", "Interrupt") and
         recovery.get("execution_engine") == "wasm" and recovery.get("timeout_ms", math.inf) < 18000 and recovery.get("recovery", {}).get("reference_equal") is True,
         "linked-recovery.json", "test")

    booleans = read("linked-booleans.json")
    case("PY-009", "Frozen CBPF cut, join and intersect: two exact pinned callbacks each, with the target returned by the first callback.",
         booleans, all(booleans.get(name, {}).get("reference_equal") is True
                       and booleans.get(name, {}).get("calls") == 2 for name in ("cut", "join", "intersect")),
         "linked-booleans.json", "test")

    control = read("control-check.json")
    case("CAD-001", "Automatic local discovery and authenticated desktop check; wrong token and closed desktop rejected.",
         control, all(control.get(k) is True for k in ("automatic_discovery_verified", "wrong_token_refused", "closed_desktop_refused", "original_geometry_preserved")) and
         control.get("independent_revision_before") is not None and
         control.get("independent_revision_before") == control.get("independent_revision_after") and
         tasks.get("control", {}).get("status") == "passed", "control-check.json", "control")
    model = read("model-check.json")
    case("CAD-002", "Actual CBPF Box: one closed body, volume 24000 mm³, exact independent measurement, no interpreter on PATH; invalid and missing model source refused; load callback and post-write scope denial checked; partial stage not activated; previous documents unchanged.",
         model, geometry_matches(model, 24000, [-30,-20,20], [30,20,30], .001, .001) and
         all(model.get(k) is True for k in ("no_system_python_path", "previous_documents_preserved",
             "source_file_unchanged", "invalid_source_refused", "missing_model_refused", "load_callback_refused",
             "scope_denial_sticky", "partial_stage_not_activated", "new_tab_active")),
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
        if name == "large_box":
            valid = valid and result.get("diagnostic_verified") is True
        case(identifier, f"{name}: one closed body; volume {volume:.9f} mm³; bounds {low} to {high} mm; exact independent measurement; source and earlier CAD documents unchanged.",
             result, valid, "primitive-check.json", "control")

    for identifier, name, volume, low, high in (
        ("CAD-007", "cut", 22000, [-30,-20,-5], [30,20,5]),
        ("CAD-008", "join", 3700, [-10,-10,-2.5], [10,10,10.5]),
        ("CAD-009", "intersect", 2000, [-10,-5,-5], [10,5,5]),
    ):
        result = primitives.get(name, {})
        valid = (geometry_matches(result, volume, low, high, 1e-5, 1e-6, 1e-6, calls=2) and
                 all(result.get(k) is True for k in ("previous_documents_preserved", "source_file_unchanged", "new_tab_active")))
        case(identifier, f"{name}: two native callbacks; one closed body; volume {volume} mm³; bounds {low} to {high} mm; exact independent measurement; source and earlier CAD documents unchanged.",
             result, valid, "primitive-check.json", "control")

    linked = read("linked-representative-models.json")
    case("PY-010", "Representative parameter, sketch, multi-body and nested component models match their pinned callback sequences, including more than eight calls.",
         linked, all(linked.get(name, {}).get("reference_equal") is True
                     and linked.get(name, {}).get("calls") == count
                     for name, count in (("parameter_box",6),("sketch_plate",5),("independent_bodies",2),("nested_components",15))),
         "linked-representative-models.json", "test")
    models = read("representative-models.json")
    def model_completed(name, calls, bodies):
        item = models.get(name, {})
        geometry = item.get("independent_measurement", {})
        return (item.get("execution_engine") == "wasm" and isinstance(item.get("native_calls"), int) and item["native_calls"] > 0
                and item.get("design", {}).get("backend") == "solidcraft"
                and geometry.get("body_count") == bodies and item.get("measurement") == geometry
                and all(item.get(k) is True for k in ("previous_documents_preserved", "source_file_unchanged", "new_tab_active")))
    parameter_rows = models.get("parameter_box", {}).get("parameter_table", {}).get("parameters", [])
    sketch_rows = models.get("sketch_plate", {}).get("sketches", [])
    case("CAD-010", "Run representative parameter, sketch-only and multi-body models through the unchanged CBPF library and document-targeted transport.",
         models, all(model_completed(*args) for args in (("parameter_box",6,1),("sketch_plate",5,0),("independent_bodies",2,2)))
         and {row.get("name"):row.get("value") for row in parameter_rows} ==
             {"width_mm":60,"wall_mm":3,"inner_mm":54,"height_mm":10,"scale_ratio":2}
         and any(row.get("name") == "Plate" and row.get("profiles") == 3 for row in sketch_rows),
         "representative-models.json", "control")

    dog = models.get("flex_bench_dog", {})
    dog_calls = dog.get("native_calls", 0)
    case("CAD-011", "Maintainer's standalone FlexBenchDog source: more than eight callbacks; one closed body; catalog nominal bounds and volume; existing documents and source preserved.",
         dog, isinstance(dog_calls, int) and dog_calls > 8 and
         geometry_matches(dog, 11711.40681062187, [-11,-11,-20], [11,11,20], .05, .0001, calls=dog_calls) and
         all(dog.get(k) is True for k in ("previous_documents_preserved", "source_file_unchanged", "new_tab_active")),
         "representative-models.json", "control")

    local_models = {name: models.get(name, {}) for name in ("configured_body", "sheet_blank", "presentation")}
    def local_model_completed(name, volume):
        item = local_models[name]
        geometry = item.get("independent_measurement", {})
        bodies = geometry.get("bodies", [])
        body = bodies[0] if len(bodies) == 1 else {}
        return (model_completed(name, None, 1) and body.get("closed") is True
                and near(body.get("volume_mm3"), volume, .001)
                and item.get("design", {}).get("bodies") == [body.get("name")]
                and all(item.get(key) is True for key in ("parameter_observation_verified",
                    "previous_revisions_preserved", "original_local_state_preserved")))
    configuration = local_models["configured_body"].get("document_local_state", {}).get("configuration", {})
    sheet_rules = local_models["sheet_blank"].get("document_local_state", {}).get("sheet_rules", {})
    sheet_rule = next((row.get("values", {}) for row in sheet_rules.get("rules", [])
                       if row.get("rule", {}).get("name") == "Forge Sheet"), {}) or {}
    presentation = local_models["presentation"]
    material = presentation.get("document_local_state", {}).get("material_definition", {})
    appearance = presentation.get("document_local_state", {}).get("appearance", {})
    presented = (presentation.get("independent_measurement", {}).get("bodies") or [{}])[0]
    case("CAD-012", "Ordinary WASM Run accepts document-owned configurations, sheet rules and custom material; exact native metadata, geometry, prior revisions and original state verified.",
         local_models if any(local_models.values()) else {},
         all(local_model_completed(name, volume) for name, volume in (
             ("configured_body",6400), ("sheet_blank",6400), ("presentation",1000)))
         and configuration.get("active") == "Medium" and configuration.get("matches") is True
         and configuration.get("columns") == ["param:size_mm"]
         and [(row.get("name"), row.get("values", {}).get("param:size_mm"))
              for row in configuration.get("rows", [])] == [("Medium","80 mm"),("Small","60 mm")]
         and sheet_rules.get("active") == "Forge Sheet"
         and all(near(sheet_rule.get(key), expected, .001) for key, expected in (
             ("thickness",2), ("bend_radius",2), ("k_factor",.44)))
         and presented.get("material") == "PETG prototype"
         and near(presented.get("density_g_cm3"),1.27,.001) and near(presented.get("mass_g"),1.27,.001)
         and material.get("user") is True and near(material.get("density_g_cm3"),1.27,.001)
         and str((material.get("appearance") or {}).get("color", "")).upper() == "#30343B"
         and str(((appearance.get("body") or {}).get("appearance") or {}).get("color", "")).upper() == "#B80D0A",
         "representative-models.json", "control")

    gui = read("gui-model-check.json")
    case("GUI-001", "Run the second unsaved editor tab, produce a closed 18000 mm³ Box and keep both dirty tabs, the original source file and prior CAD documents.",
         gui, gui.get("source_tabs") == 2 and gui.get("dirty_source_tabs") == 2 and
         all(gui.get(k) is True for k in ("background_source_preserved", "source_file_unchanged",
                                       "previous_documents_preserved", "new_tab_active")) and
         geometry_matches(gui, 18000, [-22.5,-20,20], [22.5,20,30], .001, .001),
         "gui-model-check.json", "control")
    parameter_gui = read("gui-parameter-check.json")
    case("UI-006", "Confirmed parameter table matches independently inspected generated document; actual window renders five named rows in both themes; pending edit and revert do not modify the source or CAD.",
         parameter_gui, parameter_gui.get("parameter_observation_verified") is True
         and parameter_gui.get("parameter_draft_verified") is True
         and parameter_gui.get("parameter_rows_rendered") == 5 and parameter_gui.get("parameter_themes_rendered") == 3
         and all(parameter_gui.get(k) is True for k in ("source_file_unchanged","previous_documents_preserved","new_tab_active"))
         and geometry_matches(parameter_gui,68000,[-40,-42.5,-5],[40,42.5,5],.001,.001,calls=6)
         and all(models.get(name,{}).get("parameter_observation_verified") is True for name in ("parameter_box","flex_bench_dog")),
         "gui-parameter-check.json / representative-models.json", "control")
    parameter_docs = parameter_gui.get("parameter_documents", [])
    case("UI-007", "Apply width and wall together, then change wall again retaining the earlier width. Both new CAD tabs are distinct; earlier confirmed parameter values, geometry and Python source remain unchanged.",
         parameter_gui, parameter_gui.get("parameter_apply_verified") is True
         and len(parameter_docs) == 3 and len({doc.get("document_id") for doc in parameter_docs}) == 3
         and all(doc.get("measurement") == doc.get("independent_measurement") and
                 near((doc.get("measurement",{}).get("bodies") or [{}])[0].get("volume_mm3"), volume,.001)
                 for doc,volume in zip(parameter_docs,(56980,70520,68000)))
         and parameter_gui.get("previous_documents_preserved") is True and parameter_gui.get("source_file_unchanged") is True,
         "gui-parameter-check.json", "control")
    history_docs = parameter_gui.get("run_history_documents", [])
    case("UI-008", "Runs renders older and current source results, filters by source tab, retains three independent CAD observations and does not change the live binding or issue CAD requests when browsing.",
         parameter_gui, parameter_gui.get("run_history_verified") is True
         and len(history_docs) == len(parameter_docs) == 3
         and all(history.get("document_id") == doc.get("document_id")
                 and history.get("measurement") == doc.get("independent_measurement")
                 and history.get("parameter_observation") == doc.get("parameter_observation")
                 and history.get("applied_parameters") == doc.get("applied_parameters")
                 for history, doc in zip(history_docs, parameter_docs))
         and parameter_gui.get("previous_documents_preserved") is True
         and parameter_gui.get("source_file_unchanged") is True,
         "gui-parameter-check.json", "control")
    smoke_path = root / "gui-out.txt"
    smoke = smoke_path.read_text(encoding="utf-8").strip() if smoke_path.is_file() else ""
    smoke_error = root / "gui-error.txt"
    smoke_observation = smoke
    if not smoke_observation and tasks.get("gui", {}).get("status") == "failed":
        smoke_observation = (smoke_error.read_text(encoding="utf-8", errors="replace").strip()
                             if smoke_error.is_file() else tasks["gui"].get("error", "GUI check failed"))
    case("GUI-002", "Actual desktop window opens and handles the failed connection smoke check.",
         smoke_observation, smoke.splitlines()[:1] == ["GUI smoke passed"], "gui-out.txt" if smoke else "gui-error.txt", "gui")
    workbench = read("workbench-check.json")
    case("UI-009", "Open the matched CBPF reference, search Box, render and copy its exact signature without editing source or issuing CAD commands.",
         workbench, workbench.get("reference_verified") is True
         and workbench.get("reference_operation") == "primitives3d.box"
         and workbench.get("reference_signature") == "Box(length, width, height, *, anchor=Anchor.CENTER, name=None)"
         and workbench.get("reference_source_unchanged") is True
         and workbench.get("reference_no_cad") is True,
         "workbench-check.json", "gui")
    assistant = read("assistant-check.json")
    case("UI-010", "Actual Assistant dock opens without launching, connects explicitly, renders streamed text and permission denial, cancels and disconnects without changing source or CAD.",
         assistant, all(assistant.get(key) is True for key in ("explicit_connect", "configuration_confirmed", "stream_rendered", "permission_denial_rendered", "cancel_drained", "disconnected", "panel_closed", "source_unchanged", "no_cad", "peer_verified")),
         "assistant-check.json", "gui")
    case("UI-011", "Explicit source and version-matched API context preview matches the deterministic peer payload; stale and oversized submissions are refused; accepted context clears without changing editor, saved file or CAD.",
         assistant, all(assistant.get(key) is True for key in ("oversize_refused", "stale_context_refused", "context_preview_verified", "context_peer_verified", "context_cleared", "saved_source_unchanged", "source_unchanged", "no_cad")),
         "assistant-check.json", "gui")
    case("UI-012", "Select and render one exact complete Python replacement from a normally finished source-bound Assistant reply, refuse ineligible and duplicate selections, detect changed source and dismiss without mutation.",
         assistant, all(assistant.get(key) is True for key in ("proposal_reviewed", "proposal_alternate_selected", "proposal_stale_detected", "proposal_ineligible_refused", "proposal_overwrite_refused", "proposal_dismissed", "source_unchanged", "saved_source_unchanged", "no_cad", "context_peer_verified")),
         "assistant-check.json", "gui")
    case("UI-013", "Explicit source approval applies the exact selected replacement once, refuses stale/wrong/replayed approvals and a locally cancelled context, preserves the saved file, background source and CAD state.",
         assistant, all(assistant.get(key) is True for key in ("proposal_applied", "approval_stale_refused", "approval_wrong_id_refused", "approval_replay_refused", "background_source_preserved", "cancelled_context_refused", "saved_source_unchanged", "no_cad")),
         "assistant-check.json", "gui")
    case("UI-014", "The actual approval owner refuses modal and unapplied parameter-draft guards, preserving the candidate and source until ordinary approval is available.",
         assistant, all(assistant.get(key) is True for key in ("approval_modal_refused","approval_parameter_draft_refused")),
         "assistant-check.json", "gui")
    reviewed = read("reviewed-model-check.json")
    reviewed_trace = reviewed.get("communication", [])
    reviewed_id = reviewed.get("run_action_id")
    reviewed_operations = [row.get("operation") for row in reviewed_trace if row.get("action_id") == reviewed_id]
    reviewed_before = [row.get("operation") for row in reviewed_trace if row.get("action_id") != reviewed_id]
    case("UI-015", "Separate ordinary Run of the exact reviewed fixture creates one new unsaved CAD document, with independently measured centered 1 x 2 x 3 mm box and preserved earlier documents, source file and history binding.",
         reviewed, all(reviewed.get(key) is True for key in ("assistant_disconnected","no_cad_before_connect","pre_run_read_only",
                  "history_source_matches","background_source_preserved","source_file_unchanged","previous_documents_preserved",
                  "new_tab_active","exact_inventory_verified","peer_verified"))
         and reviewed.get("approved_source") == "from cbpf import Box\nmodel = Box(1, 2, 3)\n"
         and reviewed.get("source_tabs") == reviewed.get("dirty_source_tabs") == 2
         and type(reviewed_id) is int and reviewed_id > 0
         and 0 < len(reviewed_trace) <= 256 and all(row.get("status") == "Success" for row in reviewed_trace)
         and reviewed_before == ["document.revision","document.list","document.revision"]
         and [row.get("operation") for row in reviewed_trace[:3]] == reviewed_before
         and reviewed_operations.count("file.new") == reviewed_operations.count("solid.box") == 1
         and {"inspect.measure","document.activate"} <= set(reviewed_operations)
         and geometry_matches(reviewed, 6, [-.5,-1,-1.5], [.5,1,1.5], .001,.001),
         "reviewed-model-check.json", "control")
    case("UI-016", "Explicitly selected retained failed Run context matches the independent peer payload, pending/stale results are refused, accepted selection clears without changing editor, history, saved file or CAD.",
         assistant, all(assistant.get(key) is True for key in ("run_result_selected", "run_result_pending_refused", "run_result_stale_refused", "run_result_preview_verified", "run_result_cleared", "run_history_unchanged", "run_result_peer_verified", "saved_source_unchanged", "no_cad", "background_source_preserved")),
         "assistant-check.json", "gui")
    case("UI-017", "Actual retained successful Run is sent alone to a separate deterministic peer; exact preview and independent geometry/parameter projection agree; no additional CAD commands or source proposal authority.",
         reviewed, all(reviewed.get(key) is True for key in ("feedback_preview_verified", "feedback_trace_unchanged", "feedback_history_unchanged", "feedback_no_proposal_authority", "feedback_context_cleared", "feedback_disconnected", "feedback_peer_verified", "feedback_parameter_observation_verified", "source_file_unchanged", "previous_documents_preserved", "exact_inventory_verified"))
         and bool(reviewed.get("feedback_received"))
         and reviewed.get("feedback_received") == reviewed.get("feedback_expected")
         and set(reviewed.get("feedback_received", {})) == {"question","run_result"}
         and reviewed.get("feedback_received", {}).get("run_result", {}).get("outcome") == "succeeded",
         "reviewed-model-check.json", "control")
    blocked_cad = read("assistant-blocked-cad.json")
    restricted = assistant.get("sandbox_required") is True
    if restricted:
        deny_keys = ("sandbox_required", "direct_connect_refused", "native_dock_verified",
                     "approval_refused", "no_process", "source_unchanged", "no_cad",
                     "panel_closed", "saved_source_unchanged", "peer_not_launched")
        gui_denied = all(assistant.get(key) is True for key in deny_keys)
        cad_denied = all(blocked_cad.get(key) is True for key in deny_keys +
                         ("previous_documents_preserved", "exact_inventory_verified", "original_revision_preserved"))
        case("SEC-001", "Uncontained agent launch and source application refused in actual docked and native GUI.",
             assistant, gui_denied, "assistant-check.json", "gui")
        case("SEC-002", "Same refusal with live SolidCraft, independently preserved inventory, revision and geometry.",
             blocked_cad, cad_denied, "assistant-blocked-cad.json", "control")
        # These are retained requirements, not passed checks. Only the exact
        # negative evidence permits restricted-scope acceptance.
        if gui_denied and cad_denied:
            for row in rows:
                if row["id"] in {f"UI-{i:03d}" for i in range(10,18)}:
                    row.update(status="SKIP", summary="Unavailable: mandatory sandbox not implemented.",
                               observed={}, evidence="assistant-check.json; assistant-blocked-cad.json")
    case("UI-001", "Actual window renders all three diagnostics tabs, light and dark themes and collapsed dock; observed connection failure appears in Problems.",
         workbench, workbench.get("rendered_panels") == 7 and workbench.get("rendered_themes") == 3 and
         workbench.get("collapsed_rendered") is True and workbench.get("connection_problem_recorded") is True,
         "workbench-check.json", "gui")
    exchanges = gui.get("communication", [])
    case("UI-002", "Real GUI model run records its source and result in Output, and actual CAD exchange IDs, operation names, outcomes and durations in Communication.",
         {"output_verified":gui.get("workbench_output_verified"),"communication":exchanges} if gui else {},
         gui.get("workbench_output_verified") is True and gui.get("communication_verified") is True and
         0 < len(exchanges) <= 256 and all(set(row) == {"action_id","request_id","operation","status","duration_ms"} and row["status"] == "Success" for row in exchanges) and
         {row["operation"] for row in exchanges} >= {"solid.box","file.new","inspect.measure","document.activate"},
         "gui-model-check.json", "control")

    windows = str(plan.get("platform", "")).lower().startswith("windows")
    case("UI-003", "Multiline Unicode text survives the real GUI paste, cut, paste, copy and paste path. On Windows CI, another process seeds and reads the system clipboard.",
         {key: workbench[key] for key in ("clipboard_round_trip","clipboard_external_seed","clipboard_external_verified") if key in workbench},
         workbench.get("clipboard_round_trip") is True and
         (not windows or (workbench.get("clipboard_external_seed") is True and workbench.get("clipboard_external_verified") is True)),
         "workbench-check.json", "gui")
    palette = workbench.get("palettes", {})
    case("UI-004", "The actual workbench configures all 20 specified style roles in each theme, including the toolbar, status bar and editor. Reference: previous change 0307 with documented contrast adjustments.",
         palette, not differences(palette), "workbench-check.json", "gui")
    project = read("project-check.json")
    case("UI-005", "Actual Project Explorer opens three independent tabs, saves the typed project descriptor, refuses unsupported project import execution, refreshes the inventory and preserves it on failed scan.",
         project, project.get("source_tabs") == 3 and project.get("dirty_tabs") == 2 and
         all(project.get(key) is True for key in ("project_saved","project_run_refused","refresh_verified","failed_scan_preserved","source_files_unchanged")) and
         project.get("settings") == {"schema":1,"entry":"model.py","import_paths":["helpers"]},
         "project-check.json", "gui")
    rust_log = root / "rust-test-output.txt"
    individual = []
    if rust_log.is_file():
        for name, result in re.findall(r"^test (\S+) \.\.\. (ok|FAILED|ignored).*?$",
                                       rust_log.read_text(encoding="utf-8", errors="replace"), re.MULTILINE):
            individual.append({"name": name, "status": {"ok":"PASS", "FAILED":"FAIL", "ignored":"SKIP"}[result]})
    for identifier, expected in (("MAN-001", "Native Windows Open and Save dialogs: manual interaction."),
                                 ("MAN-002", "Compare the workbench appearance and normal interaction with the established Remote interface."),
                                 ("MAN-003", "Physical Ctrl+C, Ctrl+V and Ctrl+X keyboard shortcuts with another desktop application."),
                                 ("MAN-004", "Native Windows folder and project dialogs, cancellation, and mouse-driven Explorer navigation."),
                                 ("MAN-005", "Configured real agent: explicit context preview, chat, cancellation and disconnect.")):
        rows.append({"id":identifier, "requirement":requirement(identifier), "expected":expected,
                     "observed":"Not manually tested", "summary":"Not manually tested.",
                     "status":"SKIP", "evidence":"", "task":"manual"})
    required_tests = {"linked_frozen_imports_and_model_ir",
                      "linked_box_sphere_cylinder_and_large_source",
                      "linked_refusal_timeout_and_recovery",
                      "linked_box_boolean_callbacks", "linked_representative_model_callbacks"}
    passed_tests = {row["name"] for row in individual if row["status"] == "PASS"}
    report = {"schema":1, "environment":plan, "executable":manifest, "cases":rows,
              "individual_rust_tests":individual, "tasks":tasks,
              "assistant_acceptance": not restricted and all(row["status"] == "PASS" for row in rows if row["id"] in {f"UI-{i:03d}" for i in range(10,18)}),
              "restricted_assistant": restricted,
              "automated_acceptance": all(row["status"] == "PASS" or
                    (restricted and row["status"] == "SKIP" and row["id"] in {f"UI-{i:03d}" for i in range(10,18)})
                    for row in rows if row["task"] != "manual")
              and required_tests <= passed_tests and not any(row["status"] == "FAIL" for row in individual)
              and all(tasks.get(k, {}).get("status") == "passed" for k in
                      ("build","test","transport","execution","cbpf-source","gui","control"))}
    counts = {status: sum(row["status"] == status for row in rows)
              for status in ("PASS", "FAIL", "SKIP", "NOT RUN / NO EVIDENCE")}
    report["case_counts"] = counts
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
            f"<p>Automated acceptance of {'the restricted build' if restricted else 'this platform'}: <strong>{'PASS' if report['automated_acceptance'] else 'INCOMPLETE / FAIL'}</strong>. Manual acceptance is separate.</p>",
            "<p><strong>Assistant unavailable:</strong> external process sandbox and isolated model execution are not implemented. Assistant functionality is not accepted.</p>" if restricted else "",
            f"<p>Acceptance cases: {counts['PASS']} passed, {counts['FAIL']} failed, "
            f"{counts['SKIP']} skipped, {counts['NOT RUN / NO EVIDENCE']} without evidence.</p>",
            "<h2>Executable and environment</h2><p>"+escape(str(plan.get("platform", "Unknown platform")))+"</p>"
            "<details><summary>Exact executable identity and verification environment</summary><pre>"+
            pretty({"executable":manifest,"environment":plan})+"</pre></details>",
            "<h2>Acceptance cases</h2><table><tr><th>ID / change</th><th>Expected result</th><th>Observed result</th><th>Status / evidence</th></tr>"]
    for row in rows:
        source = row["evidence"]
        link = f"<br><a href='{escape(source, quote=True)}'>{escape(source)}</a>" if source else ""
        page.append(f"<tr><td>{escape(row['id'])}<br>{escape(row['requirement'])}</td><td>{escape(row['expected'])}</td>"
                    f"<td>{escape(row['summary'])}<details><summary>Raw observation</summary><pre>{pretty(row['observed'])}</pre></details></td>"
                    f"<td class='{escape(row['status'])}'>{escape(row['status'])}{link}</td></tr>")
    page.append("</table><h2>Individual Rust test outcomes</h2><p><a href='rust-test-output.txt'>Raw test log</a></p><table><tr><th>Test name</th><th>Status</th></tr>")
    for row in individual:
        page.append(f"<tr><td>{escape(row['name'])}</td><td>{escape(row['status'])}</td></tr>")
    page.append("</table><h2>Task results</h2><pre>"+pretty(tasks)+"</pre></html>")
    (root / "TEST-REPORT.html").write_text("\n".join(page), encoding="utf-8")
    return report
