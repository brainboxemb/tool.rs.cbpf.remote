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
    if identifier == "CAD-014":
        def volume(stage):
            bodies = stage.get("geometry", {}).get("bodies", [])
            return bodies[0].get("volume_mm3", "?") if len(bodies) == 1 else "?"
        edits = observed.get("edits", {})
        return (f"Initial: {volume(observed.get('initial', {}))} mm³; "
                f"reopened: {volume(observed.get('reopened', {}))} mm³; "
                f"width edit: {volume(edits.get('width_mm', {}))} mm³; "
                f"diameter edit: {volume(edits.get('hole_diameter_mm', {}))} mm³; "
                f"previous documents preserved: {observed.get('previous_documents_preserved', '?')}; "
                f"source unchanged: {observed.get('source_unchanged', '?')}.")
    if identifier in ("CAD-015", "CAD-016"):
        def volume(stage):
            bodies = stage.get("geometry", {}).get("bodies", [])
            return bodies[0].get("volume_mm3", "?") if len(bodies) == 1 else "?"
        return (f"Draft +5°: {volume(observed.get('initial', {}))} mm³; "
                f"reopened: {volume(observed.get('reopened', {}))} mm³; "
                f"Draft -5°: {volume(observed.get('edited', {}))} mm³; "
                f"edited reopen: {volume(observed.get('edited_reopened', {}))} mm³; "
                f"previous documents preserved: {observed.get('previous_documents_preserved', '?')}.")
    if identifier in ("CAD-017", "CAD-018"):
        def volume(stage):
            bodies = stage.get("geometry", {}).get("bodies", [])
            return bodies[0].get("volume_mm3", "?") if len(bodies) == 1 else "?"
        return (f"Initial count 3: {volume(observed.get('initial', {}))} mm³; "
                f"edited count 2: {volume(observed.get('edited', {}))} mm³; "
                f"saved reopen: {volume(observed.get('edited_reopened', {}))} mm³; "
                f"previous documents preserved: {observed.get('previous_documents_preserved', '?')}.")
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
    if identifier == "MCP-001":
        return "I075"
    if identifier == "MCP-002":
        return "I079"
    if identifier in ("SEC-001", "SEC-002"):
        return "I043 / I051"
    if identifier in ("UI-006", "UI-007"):
        return "I031"
    if identifier == "UI-008":
        return "I032"
    if identifier == "UI-021":
        return "I100 / I101 / I102 / I105 / I106"
    if identifier == "UI-020":
        return "I080"
    if identifier == "UI-019":
        return "I081"
    if identifier == "UI-018":
        return "I078"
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
    if identifier in ("CAD-017", "CAD-018"):
        return "I115"
    if identifier in ("CAD-015", "CAD-016"):
        return "I112"
    if identifier == "CAD-014":
        return "I095a / I110"
    if identifier == "CAD-013":
        return "I070"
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
        return (geometry.get("body_count") == 1 and body.get("closed") is True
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
    case("CAD-002", "Actual CBPF Box: one closed body, volume 24000 mm³, exact independent measurement, no interpreter on PATH; invalid and missing model source refused; previous documents unchanged.",
         model, geometry_matches(model, 24000, [-30,-20,20], [30,20,30], .001, .001) and
         all(model.get(k) is True for k in ("no_system_python_path", "previous_documents_preserved",
             "source_file_unchanged", "invalid_source_refused", "missing_model_refused", "new_tab_active")),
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
        return (isinstance(item.get("native_calls"), int) and item["native_calls"] > 0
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

    flange = models.get("bolted_flange", {})
    flange_calls = flange.get("native_calls", 0)
    expected_flange = {"flange_diameter_mm": (100, "mm"), "flange_thickness_mm": (10, "mm"),
                       "hub_diameter_mm": (44, "mm"), "hub_height_mm": (16, "mm"),
                       "bore_diameter_mm": (24, "mm"), "bolt_diameter_mm": (9, "mm"),
                       "bolt_circle_mm": (70, "mm"), "bolt_count": (6, "")}
    flange_rows = flange.get("parameter_table", {}).get("parameters", [])
    case("CAD-013", "Exact catalog Bolted Flange source: nominal volume and bounds; eight named parameters and units independently confirmed; stable generated-document revision; source and earlier documents preserved.",
         flange, type(flange_calls) is int and flange_calls > 0
         and geometry_matches(flange, 87289.15187999241, [-50,-50,0], [50,50,26], .01, .0001, calls=flange_calls)
         and all(flange.get(k) is True for k in ("previous_documents_preserved", "source_file_unchanged", "new_tab_active", "parameter_observation_verified"))
         and flange.get("catalog_source_blob") == "5135ff31abeada8a62fb86d3c5486809e00d2055"
         and flange.get("parameter_error", "missing") is None
         and flange.get("independent_revision_before") is not None
         and flange.get("independent_revision_before") == flange.get("independent_revision_after")
         and flange.get("parameter_observation") == {**flange.get("independent_revision_after", {}), "table": flange.get("independent_parameter_table")}
         and len(flange_rows) == len(expected_flange)
         and {row.get("name"): (row.get("value"), row.get("unit")) for row in flange_rows} == expected_flange
         and all(row.get("error", "missing") is None for row in flange_rows),
         "representative-models.json", "control")

    bracket = read("bracket-desktop-delegated.json")

    def bracket_geometry(stage, width, diameter):
        geometry = stage.get("geometry", {})
        bodies = geometry.get("bodies", [])
        body = bodies[0] if len(bodies) == 1 else {}
        bounds = body.get("bbox", {})
        volume = (6 * (40 + 30 - 6) - 4 * (1 - math.pi / 4)) * width
        volume -= 2 * math.pi * (diameter / 2) ** 2 * 6
        def coordinates(actual, expected):
            return isinstance(actual, list) and len(actual) == len(expected) and all(
                near(x, y, .0001) for x, y in zip(actual, expected))
        if not (geometry.get("body_count") == 1 and body.get("closed") is True
                and near(body.get("volume_mm3"), volume, .01)
                and near(stage.get("expected_volume_mm3"), volume, .01)
                and coordinates(bounds.get("min"), [0, -width / 2, -30])
                and coordinates(bounds.get("max"), [40, width / 2, 0])):
            return False
        centers = [(25, -(width / 2 - 15)), (25, width / 2 - 15)]
        bores = stage.get("bores", [])
        if not isinstance(bores, list) or not bores:
            return False
        matches = []
        for bore in bores:
            origin, axis = bore.get("origin"), bore.get("axis")
            if not (isinstance(origin, list) and len(origin) == 3
                    and isinstance(axis, list) and len(axis) == 3
                    and near(axis[0], 0, .0001) and near(axis[1], 0, .0001)
                    and (near(axis[2], 1, .0001) or near(axis[2], -1, .0001))
                    and near(bore.get("radius"), diameter / 2, .0001)):
                return False
            matched = [center for center in centers if coordinates(origin[:2], center)]
            if len(matched) != 1:
                return False
            matches.extend(matched)
        if set(matches) != set(centers):
            return False
        void = [[x, y, z] for x, y in centers for z in (0, -3, -6)]
        material = [[x + dx, y, -3] for x, y in centers
                    for dx in (-(diameter / 2 + 1), diameter / 2 + 1)]
        classification = stage.get("point_classes", {})
        parameters = stage.get("parameters", {}).get("parameters", [])
        values = {row.get("name"): row.get("value") for row in parameters}
        return (stage.get("points") == void + material
                and classification.get("body") == body.get("name")
                and not classification.get("param_warnings")
                and [row.get("class") for row in classification.get("results", [])] ==
                    ["outside"] * len(void) + ["inside"] * len(material)
                and near(values.get("width_mm"), width, .0001)
                and near(values.get("hole_diameter_mm"), diameter, .0001)
                and all(row.get("error", "missing") is None for row in parameters))

    bracket_edits = bracket.get("edits", {})
    case("CAD-014", "Exact catalog Bracket: one closed body, two through bores, saved reopen, width and diameter edits; source and earlier CAD documents preserved.",
         bracket, bracket.get("catalog_source_blob") == "add45b8c4f874012148e0a9455dcd1916db3d7fd"
         and bracket.get("new_documents") == 1
         and all(bracket.get(k) is True for k in ("passed", "source_unchanged", "stage_active",
                 "new_tab_unsaved", "previous_documents_preserved"))
         and bracket.get("measurement") == bracket.get("initial", {}).get("geometry")
         and set(bracket_edits) == {"width_mm", "hole_diameter_mm"}
         and all(bracket_geometry(stage, width, diameter) for stage, width, diameter in (
             (bracket.get("initial", {}), 60, 8), (bracket.get("reopened", {}), 60, 8),
             (bracket_edits.get("width_mm", {}), 70, 8),
             (bracket_edits.get("hole_diameter_mm", {}), 70, 10))),
         "bracket-desktop-delegated.json", "control")

    draft = read("draft-desktop.json")

    def draft_geometry(stage, angle, *, profile=False):
        geometry = stage.get("geometry", {})
        bodies = geometry.get("bodies", [])
        body = bodies[0] if len(bodies) == 1 else {}
        bounds = body.get("bbox", {})
        factor = math.tan(math.radians(angle))
        if profile:
            slope = math.sqrt(1.25) * factor
            volume = 12 * 54 - 12 * 12 * 6 * slope
            outer = max(6, 6 - 12 * slope)
            minimum, maximum = [12, -outer, 0], [24, outer, 6]
        else:
            volume = 20 * 6 * (12 - 20 * factor)
            outer = max(6, 6 - 20 * factor)
            minimum, maximum = [-10, -outer, -3], [10, outer, 3]
        def coordinates(actual, expected):
            return isinstance(actual, list) and len(actual) == len(expected) and all(
                near(x, y, .0001) for x, y in zip(actual, expected))
        if not (geometry.get("body_count") == 1 and body.get("closed") is True
                and near(body.get("volume_mm3"), volume, .01)
                and near(stage.get("expected_volume_mm3"), volume, .01)
                and coordinates(bounds.get("min"), minimum)
                and coordinates(bounds.get("max"), maximum)):
            return False
        points = []
        stations = ((x, z) for x in (13, 18, 23) for z in (1, 3, 5)) if profile else (
            (x, 0) for x in (-8, 0, 8))
        for x, z in stations:
            half_width = (6 - .5 * z - (24 - x) * slope if profile
                          else 6 - (x + 10) * factor)
            for sign in (-1, 1):
                points.extend([[x, sign * (half_width - .25), z],
                               [x, sign * (half_width + .25), z]])
        observed_points = stage.get("points", [])
        classification = stage.get("point_classes", {})
        row = stage.get("angle", {})
        return (len(observed_points) == len(points)
                and all(coordinates(actual, expected) for actual, expected in zip(observed_points, points))
                and classification.get("body") == body.get("name")
                and not classification.get("param_warnings")
                and [item.get("class") for item in classification.get("results", [])] ==
                    ["inside", "outside"] * (len(points) // 2)
                and row.get("name") == "draft_deg" and row.get("unit") == "deg"
                and row.get("error", "missing") is None and near(row.get("value"), angle, .0001))

    case("CAD-015", "Selected opposing planar faces: closed 20 x 12 x 6 prism, +5 and -5 degree Draft, independent volume and side points, both saved reopens and preserved source and earlier documents.",
         draft, draft.get("source_blob") == "e5687d63fd4062d30b7badfbcf5b17af5995cb78"
         and all(draft.get(k) is True for k in ("passed", "new_tab_unsaved", "source_unchanged",
                                                "previous_documents_preserved"))
         and draft.get("measurement") == draft.get("initial", {}).get("geometry")
         and all(draft_geometry(draft.get(stage, {}), angle) for stage, angle in (
             ("initial", 5), ("reopened", 5), ("edited", -5), ("edited_reopened", -5))),
         "draft-desktop.json", "control")

    profile_draft = read("draft-profile-desktop.json")
    case("CAD-016", "Named inclined flanks on offset negative extrusion: signed Draft, analytic volume and bounds, 36 interior/exterior probes, saved reopens and preserved source and documents.",
         profile_draft, profile_draft.get("source_blob") == "1674895ae781570efec2cf6492890adff6268110"
         and all(profile_draft.get(k) is True for k in ("passed", "new_tab_unsaved", "source_unchanged",
                                                        "previous_documents_preserved"))
         and profile_draft.get("measurement") == profile_draft.get("initial", {}).get("geometry")
         and all(draft_geometry(profile_draft.get(stage, {}), angle, profile=True) for stage, angle in (
             ("initial", 5), ("reopened", 5), ("edited", -5), ("edited_reopened", -5))),
         "draft-profile-desktop.json", "control")

    def draft_repeat_geometry(stage, count, *, cut):
        geometry = stage.get("geometry", {})
        bodies = geometry.get("bodies", [])
        body = bodies[0] if len(bodies) == 1 else {}
        bounds = body.get("bbox", {})
        factor = math.tan(math.radians(3))
        delta = 20 * (6 if cut else 5) * (8 - 20 * factor)
        volume = 44 * 60 * 12 + (-2 if cut else 1) * count * delta
        def coordinates(actual, expected):
            return isinstance(actual, list) and len(actual) == len(expected) and all(
                near(x, y, .0001) for x, y in zip(actual, expected))
        if not (geometry.get("body_count") == 1 and body.get("name") == "Stock"
                and body.get("closed") is True
                and near(body.get("volume_mm3"), volume, .01)
                and near(stage.get("expected_volume_mm3"), volume, .01)
                and coordinates(bounds.get("min"), [-22, -30, 0])
                and coordinates(bounds.get("max"), [22, 30, 12 if cut else 17])):
            return False
        points, classes = [], []
        half = 4 - 10 * factor
        z = 7 if cut else 14
        for x in ((12, -12) if cut else (12,)):
            for station in range(count):
                y = -15 + 15 * station
                for sign in (-1, 1):
                    points.extend([[x, y + sign * (half - .25), z],
                                   [x, y + sign * (half + .25), z]])
                    classes.extend(["outside", "inside"] if cut else ["inside", "outside"])
            if count == 2:
                points.append([x, 15, z])
                classes.append("inside" if cut else "outside")
        observed_points = stage.get("points", [])
        classified = stage.get("point_classes", {})
        row, angle = stage.get("repeat_count", {}), stage.get("angle", {})
        return (len(observed_points) == len(points)
                and all(coordinates(actual, expected) for actual, expected in zip(observed_points, points))
                and classified.get("body") == body.get("name")
                and not classified.get("param_warnings")
                and [item.get("class") for item in classified.get("results", [])] == classes
                and row.get("name") == "repeat_count" and row.get("unit") == ""
                and row.get("error", "missing") is None and near(row.get("value"), count, .0001)
                and angle.get("name") == "draft_deg" and angle.get("unit") == "deg"
                and angle.get("error", "missing") is None and near(angle.get("value"), 3, .0001))

    for identifier, stem, source_blob, cut, description in (
        ("CAD-017", "draft-join-row", "8675168fa2dd287ab0ab58638335fc3c978f32e1", False,
         "Applied drafted join linear row on one receiver: analytic volume, bounds, retained/missing members, count edit 3 to 2 and saved reopen."),
        ("CAD-018", "draft-cut-row-mirror", "c941085b0e09fb0f3af60a6b22a5b773a181921a", True,
         "Applied drafted cut with its own YZ mirrored linear row on one receiver: analytic volume, bounds, both rows, count edit 3 to 2 and saved reopen."),
    ):
        filename = stem + "-desktop.json"
        repeated = read(filename)
        case(identifier, description, repeated, repeated.get("source_blob") == source_blob
             and all(repeated.get(k) is True for k in ("passed", "new_tab_unsaved", "source_unchanged",
                                                        "previous_documents_preserved"))
             and repeated.get("measurement") == repeated.get("initial", {}).get("geometry")
             and all(draft_repeat_geometry(repeated.get(stage, {}), count, cut=cut)
                     for stage, count in (("initial", 3), ("edited", 2), ("edited_reopened", 2))),
             filename, "control")

    mcp = read("mcp-connection-check.json")
    mcp_observation = mcp.get("observation", {})
    mcp_trace = mcp.get("communication", {})
    mcp_rows = mcp_trace.get("exchanges", [])
    expected_trace = [(action_id, action, operation) for action_id, action in
                      ((1,"Connect"),(2,"Check"),(4,"Connect"))
                      for operation in ("document.revision","document.list","document.revision")]
    case("MCP-001", "Actual local MCP connects, checks, disconnects and reconnects to SolidCraft through the workbench owner; invalid or ungranted requests refused; listener revoked; independent revision and previous geometry preserved.",
         mcp, mcp.get("action_ids") == [1,2,3,4]
         and all(mcp.get(k) is True for k in ("unauthorized_refused","ungranted_refused","invalid_arguments_refused",
             "missing_result_refused","reconnect_verified","listener_disabled","source_unchanged",
             "workbench_observation_verified","previous_documents_preserved","independent_observation_verified"))
         and mcp_observation.get("stable") is True
         and mcp.get("independent_revision") == {k:mcp_observation.get(k) for k in ("document_id","revision")}
         and mcp_trace.get("omitted") == 0
         and [(row.get("action_id"),row.get("action"),row.get("operation")) for row in mcp_rows] == expected_trace
         and all(row.get("status") == "Success" for row in mcp_rows),
         "mcp-connection-check.json", "control")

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
         and geometry_matches(parameter_gui,56980,[-37,-38.5,-5],[37,38.5,5],.001,.001,calls=6)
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
    rerun = parameter_gui.get("rerun_document") or {}
    rerun_rows = (rerun.get("parameter_observation") or {}).get("table", {}).get("parameters", [])
    case("UI-018", "Run again after two Applies uses the restored unsaved source, not Apply overrides; a fourth independently verified CAD document, all earlier history and geometry preserved.",
         parameter_gui, parameter_gui.get("rerun_verified") is True
         and parameter_gui.get("rerun_history_verified") is True
         and len(parameter_docs) == 3 and bool(rerun.get("document_id"))
         and rerun.get("document_id") == parameter_gui.get("document_id")
         and rerun.get("document_id") not in {doc.get("document_id") for doc in parameter_docs}
         and rerun.get("applied_parameters", "missing") is None
         and rerun.get("measurement") == rerun.get("independent_measurement") == parameter_gui.get("independent_measurement")
         and rerun.get("parameter_observation") == parameter_gui.get("parameter_observation")
         and {row.get("name"):row.get("value") for row in rerun_rows if row.get("source") == "user"} ==
             {"width_mm":80,"wall_mm":3,"inner_mm":74,"height_mm":10,"scale_ratio":2}
         and geometry_matches(parameter_gui,56980,[-37,-38.5,-5],[37,38.5,5],.001,.001,calls=6)
         and all(parameter_gui.get(k) is True for k in ("previous_documents_preserved","source_file_unchanged","background_source_preserved")),
         "gui-parameter-check.json", "control")
    observations = parameter_gui.get("mcp_observations", [])
    def mcp_model_matches(observation, doc, action):
        result = observation.get("run_result", {})
        trace = observation.get("communication", {})
        exchanges = trace.get("exchanges", [])
        rows = parameter_gui.get("communication", [])
        return (all(observation.get(k) is True for k in ("ungranted_refused","no_cad_traffic",
                    "source_unchanged","workbench_observation_verified","listener_disabled"))
                and bool(doc.get("parameter_observation"))
                and observation.get("parameters") == doc.get("parameter_observation")
                and bool(doc.get("document_id")) and result.get("document_id") == doc.get("document_id")
                and bool(doc.get("independent_measurement"))
                and result.get("measurement") == doc.get("independent_measurement")
                and result.get("parameters_available") is True and result.get("native_calls") == 6
                and trace.get("omitted") == 0 and bool(exchanges) and exchanges == rows[:len(exchanges)]
                and exchanges[-1].get("action") == action)
    case("MCP-002", "Read the actual second Apply and next Run through local MCP; exact independent parameters and geometry; no extra CAD traffic or new execution authority; revoke both listeners.",
         parameter_gui, parameter_gui.get("mcp_observations_verified") is True
         and len(observations) == 2 and len(parameter_docs) == 3
         and mcp_model_matches(observations[0],parameter_docs[-1],"Apply")
         and mcp_model_matches(observations[1],rerun,"Run")
         and observations[1]["communication"]["exchanges"] == parameter_gui.get("communication"),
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
         0 < len(exchanges) <= 256 and all(set(row) == {"action_id","action","request_id","operation","status","duration_ms"} and row["status"] == "Success" for row in exchanges) and
         {row["operation"] for row in exchanges} >= {"solid.box","file.new","inspect.measure","document.activate"} and
         {row["action"] for row in exchanges} >= {"Connect","Run"},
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
    case("UI-005", "Actual Project Explorer opens four independent tabs including the YAML editor, saves the typed project descriptor, refuses unsupported project import execution, refreshes the inventory and preserves it on failed scan.",
         project, project.get("source_tabs") == 4 and project.get("dirty_tabs") == 2 and
         all(project.get(key) is True for key in ("project_saved","project_run_refused","refresh_verified","failed_scan_preserved","source_files_unchanged")) and
         project.get("settings") == {"schema":1,"entry":"model.py","import_paths":["helpers"]},
         "project-check.json", "gui")
    case("UI-019", "Open Recent tracks successful ordinary file, folder and project opens, reopens without losing dirty source, reloads and clears its isolated history, with no CAD traffic.",
         project, all(project.get(key) is True for key in ("recent_order_verified","recent_reopen_verified",
             "recent_reload_verified","recent_clear_verified","recent_no_cad","recent_disk_clear_verified","source_files_unchanged"))
         and project.get("source_tabs")==4 and project.get("dirty_tabs")==2,
         "project-check.json", "gui")
    case("UI-020", "Schema 2 named project default and explicit target selection render in the workbench, retain unsaved entry/helper tabs and leave source files and descriptor untouched. Execution is explicitly refused pending project admission integration.",
         project, project.get("named_source_tabs")==7 and project.get("named_dirty_tabs")==4
         and all(project.get(key) is True for key in ("named_targets_verified","named_target_dropdown_rendered",
             "named_dirty_tabs_preserved","named_target_run_refused","named_no_cad","named_files_unchanged")),
         "project-check.json", "gui")
    case("UI-021", "Project panel switching, automatic association on open, explicit switch decisions, YAML editing and existing-tab association are verified without losing dirty source or issuing CAD commands.",
         project, all(project.get(key) is True for key in ("project_panel_switch_verified",
             "automatic_source_association_verified","project_switch_decisions_verified","yaml_editor_verified",
             "existing_tab_association_verified","source_files_unchanged","named_dirty_tabs_preserved",
             "named_files_unchanged","named_no_cad","recent_no_cad")),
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
