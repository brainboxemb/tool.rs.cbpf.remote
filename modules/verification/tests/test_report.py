import copy
import json
from cbpf_remote_verification.palette import EXPECTED_PALETTES
from pathlib import Path
import tempfile
import unittest

from cbpf_remote_verification.report import generate


class ReportTests(unittest.TestCase):
    def test_missing_evidence_cannot_be_pass(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            result = generate(root, {"platform":"test"}, {"control":{"status":"passed"}})
            self.assertFalse(result["automated_acceptance"])
            self.assertTrue(all(case["status"] != "PASS" for case in result["cases"]))
            self.assertTrue((root / "TEST-REPORT.html").is_file())
            self.assertEqual(json.loads((root / "TEST-RESULTS.json").read_text(encoding="utf-8")), result)

    def test_different_executable_hash_and_failed_rust_test_cannot_pass(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "test-binary.json").write_text('{"sha256":"old","unchanged":true}', encoding="utf-8")
            (root / "portable-manifest.json").write_text(
                '{"sha256":"new","single_executable":true,"relocated_real_cad_verified":true}', encoding="utf-8")
            (root / "rust-test-output.txt").write_text("test one ... ok\ntest two ... FAILED\n", encoding="utf-8")
            result = generate(root, {}, {})
            self.assertFalse(result["automated_acceptance"])
            self.assertEqual(result["cases"][0]["status"], "FAIL")
            self.assertEqual(result["individual_rust_tests"][1]["status"], "FAIL")

    def test_failed_gui_smoke_is_reported_as_failure(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "gui-error.txt").write_text("GUI smoke deadline: phase=11", encoding="utf-8")
            report = generate(root, {}, {"gui":{"status":"failed","error":"GUI check failed"}})
            result = next(row for row in report["cases"] if row["id"] == "GUI-002")
            self.assertEqual(result["status"], "FAIL")
            self.assertIn("phase=11", result["observed"])
            self.assertFalse(report["automated_acceptance"])

    def test_exact_executable_and_all_acceptance_cases(self):
        import math

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            digest = "a" * 64
            tasks = {name: {"status": "passed"} for name in
                     ("build", "test", "transport", "execution", "cbpf-source", "gui", "control")}

            def write(name, value):
                (root / name).write_text(json.dumps(value), encoding="utf-8")

            def model(volume, low, high):
                geometry = {"body_count": 1, "bodies": [{"name": "Body", "closed": True,
                             "volume_mm3": volume, "bbox": {"min": low, "max": high}}]}
                return {"measurement": geometry, "independent_measurement": geometry,
                        "native_calls": 1, "design": {"backend": "solidcraft", "bodies": ["Body"]},
                        "previous_documents_preserved": True, "source_file_unchanged": True,
                        "new_tab_active": True}

            write("test-binary.json", {"sha256": digest, "unchanged": True})
            write("final-binary.json", {"sha256": digest})
            manifest = {"sha256": digest, "gui_executable_sha256": digest, "single_executable": True,
                        "relocated_real_cad_verified": True, "relocated_gui_verified": True}
            write("portable-manifest.json", manifest)
            write("linked-imports.json", {"cbpf_frozen": True, "stdlib_frozen": True, "ir_equal": True})
            callbacks = {name: {"reference_equal": True, "calls": 1, "source_bytes": 100}
                         for name in ("absolute_box", "absolute_sphere", "cylinder_z", "large_box")}
            callbacks["large_box"]["source_bytes"] = 49152
            callbacks["oversize"] = {"kind": "InvalidInput", "limit_bytes": 131072}
            write("linked-callbacks.json", callbacks)
            write("linked-booleans.json", {name: {"reference_equal": True, "calls": 2}
                                           for name in ("cut", "join", "intersect")})
            write("linked-representative-models.json", {
                name: {"reference_equal":True,"calls":count} for name,count in
                (("parameter_box",6),("sketch_plate",5),("independent_bodies",2),("nested_components",15))})
            write("linked-recovery.json", {"invalid": "Runtime", "refusal": "CallbackRejected",
                                           "loop_started": True, "timeout": "Timeout", "timeout_ms": 8100,
                                           "recovery": {"reference_equal": True}})
            write("control-check.json", {"automatic_discovery_verified": True, "wrong_token_refused": True,
                                         "closed_desktop_refused": True, "original_geometry_preserved": True,
                                         "independent_revision_before": 1, "independent_revision_after": 1})
            absolute = model(24000, [-30,-20,20], [30,20,30])
            absolute.update(no_system_python_path=True, invalid_source_refused=True, missing_model_refused=True)
            write("model-check.json", absolute)
            def bracket_stage(width, diameter):
                volume = (6 * (40 + 30 - 6) - 4 * (1 - math.pi / 4)) * width
                volume -= 2 * math.pi * (diameter / 2) ** 2 * 6
                geometry = model(volume, [0, -width / 2, -30], [40, width / 2, 0])["measurement"]
                centers = [(25, -(width / 2 - 15)), (25, width / 2 - 15)]
                void = [[x, y, z] for x, y in centers for z in (0, -3, -6)]
                material = [[x + dx, y, -3] for x, y in centers
                            for dx in (-(diameter / 2 + 1), diameter / 2 + 1)]
                return {"geometry": geometry, "expected_volume_mm3": volume,
                        "bores": [{"origin": [x, y, 0], "axis": [0, 0, 1], "radius": diameter / 2}
                                  for x, y in centers],
                        "points": void + material, "point_classes": {"body": "Body",
                            "results": [{"class": c} for c in ["outside"] * 6 + ["inside"] * 4]},
                        "parameters": {"parameters": [{"name": "width_mm", "value": width, "error": None},
                            {"name": "hole_diameter_mm", "value": diameter, "error": None}]}}
            bracket = {"catalog_source_blob": "add45b8c4f874012148e0a9455dcd1916db3d7fd",
                       "passed": True, "source_unchanged": True, "stage_active": True,
                       "new_tab_unsaved": True, "previous_documents_preserved": True,
                       "new_documents": 1, "initial": bracket_stage(60, 8), "reopened": bracket_stage(60, 8),
                       "edits": {"width_mm": bracket_stage(70, 8), "hole_diameter_mm": bracket_stage(70, 10)}}
            bracket["measurement"] = bracket["initial"]["geometry"]
            write("bracket-desktop-delegated.json", bracket)
            def draft_stage(angle, *, profile=False):
                factor = math.tan(math.radians(angle))
                if profile:
                    slope = math.sqrt(1.25) * factor
                    volume = 12 * 54 - 12 * 12 * 6 * slope
                    outer = max(6, 6 - 12 * slope)
                    geometry = model(volume, [12, -outer, 0], [24, outer, 6])["measurement"]
                else:
                    volume = 20 * 6 * (12 - 20 * factor)
                    outer = max(6, 6 - 20 * factor)
                    geometry = model(volume, [-10, -outer, -3], [10, outer, 3])["measurement"]
                points = []
                stations = ((x, z) for x in (13, 18, 23) for z in (1, 3, 5)) if profile else (
                    (x, 0) for x in (-8, 0, 8))
                for x, z in stations:
                    half_width = (6 - .5 * z - (24 - x) * slope if profile
                                  else 6 - (x + 10) * factor)
                    for sign in (-1, 1):
                        points.extend([[x, sign * (half_width - .25), z],
                                       [x, sign * (half_width + .25), z]])
                return {"geometry": geometry, "expected_volume_mm3": volume, "points": points,
                        "point_classes": {"body": "Body", "results": [
                            {"class": c} for c in ["inside", "outside"] * (len(points) // 2)]},
                        "angle": {"name": "draft_deg", "unit": "deg", "value": angle, "error": None}}
            draft = {"source_blob": "e5687d63fd4062d30b7badfbcf5b17af5995cb78", "passed": True, "new_tab_unsaved": True,
                     "source_unchanged": True, "previous_documents_preserved": True,
                     "initial": draft_stage(5), "reopened": draft_stage(5),
                     "edited": draft_stage(-5), "edited_reopened": draft_stage(-5)}
            draft["measurement"] = draft["initial"]["geometry"]
            write("draft-desktop.json", draft)
            profile_draft = dict(draft, source_blob="1674895ae781570efec2cf6492890adff6268110",
                                 initial=draft_stage(5, profile=True), reopened=draft_stage(5, profile=True),
                                 edited=draft_stage(-5, profile=True), edited_reopened=draft_stage(-5, profile=True))
            profile_draft["measurement"] = profile_draft["initial"]["geometry"]
            write("draft-profile-desktop.json", profile_draft)
            def repeat_stage(count, *, cut):
                factor = math.tan(math.radians(3))
                delta = 20 * (6 if cut else 5) * (8 - 20 * factor)
                volume = 44 * 60 * 12 + (-2 if cut else 1) * count * delta
                geometry = model(volume, [-22, -30, 0], [22, 30, 12 if cut else 17])["measurement"]
                geometry["bodies"][0]["name"] = "Stock"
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
                return {"geometry": geometry, "expected_volume_mm3": volume, "points": points,
                        "point_classes": {"body": "Stock", "results": [{"class": c} for c in classes]},
                        "repeat_count": {"name": "repeat_count", "unit": "", "value": count, "error": None},
                        "angle": {"name": "draft_deg", "unit": "deg", "value": 3, "error": None}}
            repeat_fixtures = {}
            for identifier, stem, source_blob, cut in (
                ("CAD-017", "draft-join-row", "8675168fa2dd287ab0ab58638335fc3c978f32e1", False),
                ("CAD-018", "draft-cut-row-mirror", "c941085b0e09fb0f3af60a6b22a5b773a181921a", True),
            ):
                repeated = {"source_blob": source_blob, "passed": True, "new_tab_unsaved": True,
                            "source_unchanged": True, "previous_documents_preserved": True,
                            "initial": repeat_stage(3, cut=cut), "edited": repeat_stage(2, cut=cut),
                            "edited_reopened": repeat_stage(2, cut=cut)}
                repeated["measurement"] = repeated["initial"]["geometry"]
                filename = stem + "-desktop.json"
                repeat_fixtures[identifier] = (filename, repeated)
                write(filename, repeated)
            primitives = {
                "centered_box": model(24000, [-10,-15,-20], [10,15,20]),
                "large_box": model(24000, [-10,-15,-20], [10,15,20]),
                "absolute_sphere": model(4000*math.pi/3, [-5,-4,0], [15,16,20]),
                "cylinder_z": model(500*math.pi, [-5,-5,-10], [5,5,10]),
                "cut": model(22000, [-30,-20,-5], [30,20,5]),
                "join": model(3700, [-10,-10,-2.5], [10,10,10.5]),
                "intersect": model(2000, [-10,-5,-5], [10,5,5]),
            }
            for name in ("cut", "join", "intersect"):
                primitives[name]["native_calls"] = 2
            write("primitive-check.json", primitives)
            representative = {}
            for name,calls,count in (("parameter_box",6,1),("sketch_plate",5,0),("independent_bodies",2,2)):
                item = model(1, [0,0,0], [1,1,1])
                item["native_calls"] = calls
                item["measurement"]["body_count"] = count
                item["measurement"]["bodies"] = item["measurement"]["bodies"] * count
                representative[name] = item
            representative["parameter_box"]["parameter_table"] = {"parameters":[{"name":n,"value":v} for n,v in
                (("width_mm",60),("wall_mm",3),("inner_mm",54),("height_mm",10),("scale_ratio",2))]}
            representative["sketch_plate"]["sketches"] = [{"name":"Plate","profiles":3}]
            representative["flex_bench_dog"] = model(11711.40681062187, [-11,-11,-20], [11,11,20])
            representative["flex_bench_dog"]["native_calls"] = 40
            flange = model(87289.15187999241, [-50,-50,0], [50,50,26])
            flange_rows = [{"name": name, "value": value, "unit": unit, "error": None}
                           for name, value, unit in (("flange_diameter_mm",100,"mm"), ("flange_thickness_mm",10,"mm"),
                            ("hub_diameter_mm",44,"mm"), ("hub_height_mm",16,"mm"), ("bore_diameter_mm",24,"mm"),
                            ("bolt_diameter_mm",9,"mm"), ("bolt_circle_mm",70,"mm"), ("bolt_count",6,""))]
            flange_table = {"count": 8, "parameters": flange_rows}
            revision = {"document_id": "flange", "revision": 42}
            flange.update(native_calls=13, catalog_source_blob="5135ff31abeada8a62fb86d3c5486809e00d2055",
                          parameter_error=None, parameter_table=flange_table, independent_parameter_table=flange_table,
                          independent_revision_before=revision, independent_revision_after=revision,
                          parameter_observation={**revision, "table": flange_table})
            representative["bolted_flange"] = flange
            for item in representative.values(): item["parameter_observation_verified"] = True
            write("representative-models.json", representative)
            parameter_gui = model(56980, [-37,-38.5,-5],[37,38.5,5])
            parameter_gui.update(native_calls=6,parameter_observation_verified=True,
                parameter_draft_verified=True,parameter_rows_rendered=5,parameter_themes_rendered=3)
            parameter_gui["parameter_apply_verified"] = True
            parameter_gui["parameter_documents"] = [dict(model(volume,[0,0,0],[1,1,1]),document_id=str(index))
                for index,volume in enumerate((56980,70520,68000))]
            apply_doc = parameter_gui["parameter_documents"][-1]
            apply_doc["parameter_observation"] = {"document_id":apply_doc["document_id"],"revision":3,"table":{"parameters":[
                {"name":name,"value":value,"source":"user"} for name,value in
                (("width_mm",90),("wall_mm",5),("inner_mm",80),("height_mm",10),("scale_ratio",2))]}}
            parameter_gui["run_history_verified"] = True
            parameter_gui["run_history_documents"] = copy.deepcopy(parameter_gui["parameter_documents"])
            rerun_observation = {"document_id":"rerun","revision":4,"table":{"parameters":[
                {"name":name,"value":value,"source":"user"} for name,value in
                (("width_mm",80),("wall_mm",3),("inner_mm",74),("height_mm",10),("scale_ratio",2))]}}
            rerun = dict(model(56980,[-37,-38.5,-5],[37,38.5,5]),document_id="rerun",
                         applied_parameters=None,parameter_observation=rerun_observation)
            parameter_gui.update(document_id="rerun",parameter_observation=rerun_observation,
                                 rerun_document=rerun,rerun_verified=True,rerun_history_verified=True,
                                 background_source_preserved=True)
            parameter_gui["communication"] = [{"action_id":i,"action":action,"request_id":i,"operation":"inspect.measure","status":"Success","duration_ms":1}
                for i,action in enumerate(("Connect","Run","Apply","Apply","Run"),1)]
            def mcp_read(doc, rows):
                return {"parameters":doc["parameter_observation"],
                        "run_result":{"document_id":doc["document_id"],"measurement":doc["independent_measurement"],
                                      "parameters_available":True,"native_calls":6,"duration_ms":1},
                        "communication":{"omitted":0,"exchanges":rows},
                        **dict.fromkeys(("ungranted_refused","no_cad_traffic","source_unchanged",
                                        "workbench_observation_verified","listener_disabled"),True)}
            observations = [mcp_read(apply_doc,parameter_gui["communication"][:-1]),
                            mcp_read(rerun,parameter_gui["communication"])]
            parameter_gui.update(mcp_observations=observations,mcp_observations_verified=True)
            write("gui-parameter-check.json", parameter_gui)
            gui = model(18000, [-22.5,-20,20], [22.5,20,30])
            gui.update(source_tabs=2, dirty_source_tabs=2, background_source_preserved=True,
                       workbench_output_verified=True, communication_verified=True,
                       communication=[{"action_id":1,"action":"Connect","request_id":1,"operation":"document.revision","status":"Success","duration_ms":1.0}]+[
                           {"action_id":2,"action":"Run","request_id":i,"operation":name,"status":"Success","duration_ms":1.0}
                           for i,name in enumerate(("solid.box","file.new","inspect.measure","document.activate"),2)])
            write("workbench-check.json", {"rendered_panels":7,"rendered_themes":3,"collapsed_rendered":True,"connection_problem_recorded":True,
                                               "clipboard_round_trip":True,"clipboard_external_seed":True,"clipboard_external_verified":True,
                                               "reference_verified":True,"reference_operation":"primitives3d.box",
                                               "reference_signature":"Box(length, width, height, *, anchor=Anchor.CENTER, name=None)",
                                               "reference_source_unchanged":True,"reference_no_cad":True,"palettes":copy.deepcopy(EXPECTED_PALETTES)})
            write("assistant-check.json", {key:True for key in ("explicit_connect","configuration_confirmed","stream_rendered","permission_denial_rendered","cancel_drained","disconnected","panel_closed","source_unchanged","no_cad","peer_verified","oversize_refused","stale_context_refused","context_preview_verified","context_peer_verified","context_cleared","saved_source_unchanged","proposal_reviewed","proposal_alternate_selected","proposal_stale_detected","proposal_ineligible_refused","proposal_overwrite_refused","proposal_dismissed","proposal_applied","approval_stale_refused","approval_wrong_id_refused","approval_replay_refused","background_source_preserved","cancelled_context_refused","approval_modal_refused","approval_parameter_draft_refused","run_result_selected","run_result_pending_refused","run_result_stale_refused","run_result_preview_verified","run_result_cleared","run_history_unchanged","run_result_peer_verified")})
            reviewed = model(6, [-.5,-1,-1.5], [.5,1,1.5])
            reviewed.update({key:True for key in ("assistant_disconnected","no_cad_before_connect","pre_run_read_only",
                            "history_source_matches","background_source_preserved","exact_inventory_verified","peer_verified")})
            reviewed.update(approved_source="from cbpf import Box\nmodel = Box(1, 2, 3)\n",
                            source_tabs=2, dirty_source_tabs=2, run_action_id=2,
                            communication=[{"action_id":1 if i<3 else 2,"operation":op,"status":"Success"}
                                           for i,op in enumerate(("document.revision","document.list","document.revision",
                                               "file.new","solid.box","inspect.measure","document.activate"))])
            reviewed.update({key:True for key in ("feedback_preview_verified", "feedback_trace_unchanged", "feedback_history_unchanged", "feedback_no_proposal_authority", "feedback_context_cleared", "feedback_disconnected", "feedback_peer_verified", "feedback_parameter_observation_verified")})
            feedback = {"question":"Explain the measured model","run_result":{
                "kind":"Run","outcome":"succeeded","geometry":{"available":True,"body_count":1,
                    "bodies":reviewed["measurement"]["bodies"]},
                "parameters":{"available":True,"rows":[]},"diagnostic":""}}
            reviewed.update(feedback_received=feedback,feedback_expected=copy.deepcopy(feedback))
            write("reviewed-model-check.json", reviewed)
            project = {"source_tabs":4,"dirty_tabs":2,"project_saved":True,"project_run_refused":True,"refresh_verified":True,"failed_scan_preserved":True,"source_files_unchanged":True,"settings":{"schema":1,"entry":"model.py","import_paths":["helpers"]},
                       **dict.fromkeys(("recent_order_verified","recent_reopen_verified","recent_reload_verified","recent_clear_verified","recent_no_cad","recent_disk_clear_verified"),True)}
            project.update(named_source_tabs=7,named_dirty_tabs=4,**dict.fromkeys(("named_targets_verified","named_target_dropdown_rendered","named_dirty_tabs_preserved","named_target_run_refused","named_no_cad","named_files_unchanged"),True))
            project.update(dict.fromkeys(("project_panel_switch_verified", "automatic_source_association_verified",
                "project_switch_decisions_verified", "yaml_editor_verified", "existing_tab_association_verified"), True))
            write("project-check.json", project)
            mcp = dict.fromkeys(("unauthorized_refused","ungranted_refused","invalid_arguments_refused",
                "missing_result_refused","reconnect_verified","listener_disabled","source_unchanged",
                "workbench_observation_verified","previous_documents_preserved","independent_observation_verified"), True)
            mcp.update(action_ids=[1,2,3,4], observation={"document_id":"original","revision":1,"stable":True,"document_count":1},
                       independent_revision={"document_id":"original","revision":1},
                       communication={"omitted":0,"exchanges":[{"action_id":i,"action":action,"operation":op,"status":"Success"}
                           for i,action in ((1,"Connect"),(2,"Check"),(4,"Connect"))
                           for op in ("document.revision","document.list","document.revision")]})
            write("mcp-connection-check.json", mcp)
            write("gui-model-check.json", gui)
            (root / "gui-out.txt").write_text("GUI smoke passed\n", encoding="utf-8")
            log = root / "rust-test-output.txt"
            test_names = ["linked_frozen_imports_and_model_ir",
                          "linked_box_sphere_cylinder_and_large_source",
                          "linked_refusal_timeout_and_recovery",
                          "linked_box_boolean_callbacks", "linked_representative_model_callbacks"]
            log.write_text("".join(f"test {name} ... ok\n" for name in test_names), encoding="utf-8")
            report = generate(root, {}, tasks)
            self.assertTrue(report["automated_acceptance"], report["cases"])
            self.assertEqual(len([row for row in report["cases"] if row["status"] == "PASS"]), 53)
            for identifier, (filename, repeated) in repeat_fixtures.items():
                def repeat_status():
                    result = generate(root, {}, tasks)
                    return next(row["status"] for row in result["cases"] if row["id"] == identifier)
                (root / filename).unlink()
                self.assertEqual(repeat_status(), "NOT RUN / NO EVIDENCE")
                for path, invalid in (
                    (("source_blob",), "wrong"),
                    (("initial", "geometry", "bodies", 0, "volume_mm3"), 31680),
                    (("edited", "repeat_count", "value"), 3),
                    (("edited_reopened", "point_classes", "results"), []),
                    (("edited_reopened", "points"), []),
                    (("previous_documents_preserved",), False),
                ):
                    damaged = copy.deepcopy(repeated)
                    item = damaged
                    for part in path[:-1]:
                        item = item[part]
                    item[path[-1]] = invalid
                    write(filename, damaged)
                    self.assertEqual(repeat_status(), "FAIL", (identifier, path))
                damaged = copy.deepcopy(repeated)
                # Retaining the removed third member is a real geometry error.
                last = damaged["edited"]["point_classes"]["results"][-1]
                last["class"] = "inside" if last["class"] == "outside" else "outside"
                write(filename, damaged)
                self.assertEqual(repeat_status(), "FAIL", identifier)
                write(filename, repeated)
            def draft_status():
                result = generate(root, {}, tasks)
                return next(row["status"] for row in result["cases"] if row["id"] == "CAD-015")
            (root / "draft-desktop.json").unlink()
            self.assertEqual(draft_status(), "NOT RUN / NO EVIDENCE")
            for path, invalid in (
                (("source_blob",), "wrong"),
                (("initial", "geometry", "bodies", 0, "volume_mm3"), 1440),
                (("reopened", "point_classes", "results", 1, "class"), "inside"),
                (("edited", "angle", "value"), 5),
                (("edited_reopened", "points"), []),
                (("previous_documents_preserved",), False),
            ):
                damaged = copy.deepcopy(draft)
                item = damaged
                for part in path[:-1]:
                    item = item[part]
                item[path[-1]] = invalid
                write("draft-desktop.json", damaged)
                self.assertEqual(draft_status(), "FAIL", path)
            write("draft-desktop.json", draft)
            def profile_draft_status():
                result = generate(root, {}, tasks)
                return next(row["status"] for row in result["cases"] if row["id"] == "CAD-016")
            (root / "draft-profile-desktop.json").unlink()
            self.assertEqual(profile_draft_status(), "NOT RUN / NO EVIDENCE")
            for path, invalid in (
                (("source_blob",), "wrong"),
                (("initial", "geometry", "bodies", 0, "volume_mm3"), 648),
                (("reopened", "point_classes", "results", 1, "class"), "inside"),
                (("edited", "angle", "value"), 5),
                (("edited_reopened", "points"), []),
                (("previous_documents_preserved",), False),
            ):
                damaged = copy.deepcopy(profile_draft)
                item = damaged
                for part in path[:-1]:
                    item = item[part]
                item[path[-1]] = invalid
                write("draft-profile-desktop.json", damaged)
                self.assertEqual(profile_draft_status(), "FAIL", path)
            write("draft-profile-desktop.json", profile_draft)
            def bracket_status():
                result = generate(root, {}, tasks)
                return next(row["status"] for row in result["cases"] if row["id"] == "CAD-014")
            (root / "bracket-desktop-delegated.json").unlink()
            self.assertEqual(bracket_status(), "NOT RUN / NO EVIDENCE")
            for path, invalid in (
                (("passed",), False), (("previous_documents_preserved",), False),
                (("initial", "geometry", "bodies", 0, "volume_mm3"), 22988.49555921539),
                (("initial", "bores"), []), (("reopened", "point_classes", "results"), []),
                (("edits", "width_mm", "parameters", "parameters", 0, "value"), 60),
                (("edits", "hole_diameter_mm", "bores", 0, "radius"), 4),
            ):
                damaged = copy.deepcopy(bracket)
                item = damaged
                for part in path[:-1]:
                    item = item[part]
                item[path[-1]] = invalid
                write("bracket-desktop-delegated.json", damaged)
                self.assertEqual(bracket_status(), "FAIL", path)
            damaged = copy.deepcopy(bracket)
            del damaged["edits"]["hole_diameter_mm"]
            write("bracket-desktop-delegated.json", damaged)
            self.assertEqual(bracket_status(), "FAIL")
            write("bracket-desktop-delegated.json", bracket)
            for key, old, ids in (("source_tabs", 3, ("UI-005", "UI-019")), ("named_source_tabs", 6, ("UI-020",))):
                current = project[key]
                project[key] = old
                write("project-check.json", project)
                failed = {row["id"] for row in generate(root, {}, tasks)["cases"] if row["status"] == "FAIL"}
                self.assertTrue(set(ids) <= failed)
                project[key] = current
            for key in ("project_panel_switch_verified", "automatic_source_association_verified",
                        "project_switch_decisions_verified", "yaml_editor_verified", "existing_tab_association_verified"):
                for invalid in (False, None):
                    if invalid is None:
                        project.pop(key)
                    else:
                        project[key] = invalid
                    write("project-check.json", project)
                    result = generate(root, {}, tasks)
                    self.assertFalse(result["automated_acceptance"])
                    self.assertEqual(next(row["status"] for row in result["cases"] if row["id"] == "UI-021"), "FAIL")
                project[key] = True
            write("project-check.json", project)
            project["named_files_unchanged"] = False
            write("project-check.json", project)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-020"), "FAIL")
            project["named_files_unchanged"] = True
            write("project-check.json", project)
            project["recent_disk_clear_verified"] = False
            write("project-check.json", project)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-019"), "FAIL")
            project["recent_disk_clear_verified"] = True
            write("project-check.json", project)
            observations[0]["run_result"]["document_id"] = "wrong"
            write("gui-parameter-check.json", parameter_gui)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "MCP-002"), "FAIL")
            observations[0]["run_result"]["document_id"] = apply_doc["document_id"]
            write("gui-parameter-check.json", parameter_gui)
            rerun["document_id"] = "0"
            write("gui-parameter-check.json", parameter_gui)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-018"), "FAIL")
            rerun["document_id"] = "rerun"
            write("gui-parameter-check.json", parameter_gui)
            mcp["listener_disabled"] = False
            write("mcp-connection-check.json", mcp)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "MCP-001"), "FAIL")
            mcp["listener_disabled"] = True
            write("mcp-connection-check.json", mcp)
            flange["independent_revision_after"] = {"document_id": "flange", "revision": 43}
            write("representative-models.json", representative)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "CAD-013"), "FAIL")
            flange["independent_revision_after"] = revision
            write("representative-models.json", representative)
            manual = next(row for row in report["cases"] if row["id"] == "MAN-004")
            self.assertEqual((manual["status"], manual["requirement"], manual["task"]), ("SKIP", "I029", "manual"))

            assistant = json.loads((root / "assistant-check.json").read_text(encoding="utf-8"))
            assistant["context_peer_verified"] = False
            write("assistant-check.json", assistant)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-011"), "FAIL")
            assistant["context_peer_verified"] = True
            write("assistant-check.json", assistant)

            assistant["proposal_reviewed"] = False
            write("assistant-check.json", assistant)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-012"), "FAIL")
            assistant["proposal_reviewed"] = True
            write("assistant-check.json", assistant)

            assistant["approval_parameter_draft_refused"] = False
            write("assistant-check.json", assistant)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-014"), "FAIL")
            assistant["approval_parameter_draft_refused"] = True
            write("assistant-check.json", assistant)
            reviewed["history_source_matches"] = False
            write("reviewed-model-check.json", reviewed)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-015"), "FAIL")
            reviewed["history_source_matches"] = True
            reviewed["measurement"]["bodies"][0]["volume_mm3"] = 7
            write("reviewed-model-check.json", reviewed)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-015"), "FAIL")
            reviewed["measurement"]["bodies"][0]["volume_mm3"] = 6
            write("reviewed-model-check.json", reviewed)

            assistant["run_result_peer_verified"] = False
            write("assistant-check.json", assistant)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-016"), "FAIL")
            assistant["run_result_peer_verified"] = True
            write("assistant-check.json", assistant)

            reviewed["feedback_received"]["run_result"]["outcome"] = "failed_outcome_uncertain"
            write("reviewed-model-check.json", reviewed)
            self.assertEqual(next(row["status"] for row in generate(root, {}, tasks)["cases"] if row["id"] == "UI-017"), "FAIL")
            reviewed["feedback_received"] = copy.deepcopy(reviewed["feedback_expected"])
            write("reviewed-model-check.json", reviewed)

            # Windows acceptance must not mistake an internal clipboard round trip for OS integration.
            workbench = json.loads((root / "workbench-check.json").read_text(encoding="utf-8"))
            workbench["clipboard_external_verified"] = False
            write("workbench-check.json", workbench)
            self.assertFalse(generate(root, {"platform":"Windows-test"}, tasks)["automated_acceptance"])
            workbench["clipboard_external_verified"] = True
            write("workbench-check.json", workbench)

            # A valid theme switch is not enough: a wrong role must fail the report.
            workbench["palettes"]["dark"]["bar"] = "#202022"
            write("workbench-check.json", workbench)
            report = generate(root, {}, tasks)
            self.assertFalse(report["automated_acceptance"])
            self.assertEqual(next(row["status"] for row in report["cases"] if row["id"] == "UI-004"), "FAIL")
            workbench["palettes"] = copy.deepcopy(EXPECTED_PALETTES)
            write("workbench-check.json", workbench)

            # A saved project that did not refuse unsupported imports cannot qualify.
            project = json.loads((root / "project-check.json").read_text(encoding="utf-8"))
            project["project_run_refused"] = False
            write("project-check.json", project)
            report = generate(root, {}, tasks)
            self.assertFalse(report["automated_acceptance"])
            self.assertEqual(next(row["status"] for row in report["cases"] if row["id"] == "UI-005"), "FAIL")
            project["project_run_refused"] = True
            write("project-check.json", project)

            # A correct shape with the wrong callback count is not qualified.
            primitives["cut"]["native_calls"] = 1
            write("primitive-check.json", primitives)
            report = generate(root, {}, tasks)
            self.assertFalse(report["automated_acceptance"])
            self.assertEqual(next(row["status"] for row in report["cases"] if row["id"] == "CAD-007"), "FAIL")
            primitives["cut"]["native_calls"] = 2
            write("primitive-check.json", primitives)

            # A matching but incorrect measurement cannot qualify the EXE.
            absolute["measurement"]["bodies"][0]["volume_mm3"] = 23000
            write("model-check.json", absolute)
            report = generate(root, {}, tasks)
            self.assertFalse(report["automated_acceptance"])
            self.assertEqual(next(row["status"] for row in report["cases"] if row["id"] == "CAD-002"), "FAIL")

            absolute["measurement"]["bodies"][0]["volume_mm3"] = 24000
            write("model-check.json", absolute)
            manifest["gui_executable_sha256"] = "b" * 64
            write("portable-manifest.json", manifest)
            report = generate(root, {}, tasks)
            self.assertFalse(report["automated_acceptance"])
            self.assertEqual(report["cases"][0]["status"], "FAIL")

            manifest["gui_executable_sha256"] = digest
            write("portable-manifest.json", manifest)
            log.write_text("".join(f"test {name} ... ok\n" for name in test_names[:2]), encoding="utf-8")
            self.assertFalse(generate(root, {}, tasks)["automated_acceptance"])
