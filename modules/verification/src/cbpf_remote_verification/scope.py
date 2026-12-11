"""Check explicit backend scope in the disposable SolidCraft desktop."""
import hashlib
import json
from pathlib import Path
import shutil

from cbpf_remote_build.build import EVIDENCE
from .reference import ReferenceRefused, reference_call


def scoped_request(command: str, params: dict, document: str, grant: Path) -> dict:
    if not document or not grant.is_absolute():
        raise ValueError("Scope requires a host-owned document and absolute folder")
    return {"command": command, "params": params, "document": document,
            "allow_paths": [str(grant)], "design_folders": [], "allow_open_design": False}


def require_scope_refusal(action, expected: str) -> None:
    try:
        action()
    except ReferenceRefused as error:
        if error.scope != expected:
            raise AssertionError(f"Expected {expected} scope refusal, got unrelated refusal") from None
    else:
        raise AssertionError(f"Expected {expected} scope refusal, command succeeded")


def check_scope(port: int, token: str, root: Path) -> None:
    """No user files, source, paths or production authority enter this fixture."""
    evidence = {"status": "incomplete", "checks": {}, "production_scope_qualified": False}
    root = root.resolve()
    granted = root / "granted"
    protected = root / "protected"
    granted.mkdir(parents=True)
    protected.mkdir()
    checks = evidence["checks"]

    def execute(command, params, document=None, *, scoped=False):
        if scoped:
            request = scoped_request(command, params, document, granted)
        else:
            request = {"command": command, "params": params}
            if document is not None:
                request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    def state(document):
        revision = execute("document.revision", {}, document)
        assert revision["document_id"] == document
        return {"revision": revision, "measurement": execute("inspect.measure", {}, document)}

    def file_digest(path):
        with path.open("rb") as stream:
            return hashlib.file_digest(stream, "sha256").hexdigest()

    def step_digest(path):
        with path.open("rb") as stream:
            assert stream.read(13) == b"ISO-10303-21;"
        return file_digest(path)

    def new_tab(name, previous):
        result = execute("file.new", {"name": name, "new_tab": True})
        document = result["document_id"]
        assert document not in previous
        inventory = execute("document.list", {})
        assert inventory["active_document_id"] == document
        assert {row["document_id"] for row in inventory["documents"]} == previous | {document}
        assert state(document)["measurement"]["body_count"] == 0
        return document

    try:
        initial = execute("document.list", {})
        active = initial["active_document_id"]
        existing = {row["document_id"]: state(row["document_id"]) for row in initial["documents"]}
        assert active in existing

        private_doc = new_tab("Scope protected fixture", set(existing))
        execute("solid.box", {"length": 2, "width": 3, "height": 4}, private_doc)
        design = protected / "private.sc"
        source = protected / "private.step"
        execute("file.save_as", {"path": str(design)}, private_doc)
        execute("file.export", {"path": str(source), "format": "step"}, private_doc)
        private_state = state(private_doc)
        assert private_state["measurement"]["body_count"] == 1
        assert abs(private_state["measurement"]["bodies"][0]["volume_mm3"] - 24) <= 0.001
        private_design_digest = file_digest(design)
        private_step_digest = step_digest(source)
        private_row = next(row for row in execute("document.list", {})["documents"]
                           if row["document_id"] == private_doc)
        assert Path(private_row["path"]).resolve() == design
        assert private_row["dirty"] is False
        checks["protected_fixture"] = True

        allowed_source = granted / "allowed.step"
        shutil.copyfile(source, allowed_source)
        assert file_digest(allowed_source) == private_step_digest
        stage = new_tab("Scope working fixture", set(existing) | {private_doc})
        execute("file.insert_step", {"path": str(allowed_source)}, stage, scoped=True)
        stage_state = state(stage)
        geometry = stage_state["measurement"]
        assert geometry["body_count"] == 1
        assert geometry["bodies"][0]["closed"] is True
        assert abs(geometry["bodies"][0]["volume_mm3"] - 24) <= 0.001
        checks["allowed_read"] = True

        exported = granted / "allowed-export.step"
        execute("file.export", {"path": str(exported), "format": "step"}, stage, scoped=True)
        exported_digest = step_digest(exported)
        assert state(stage) == stage_state
        checks["allowed_write"] = True

        denied_export = protected / "denied.step"
        assert not denied_export.exists()
        cases = (
            ("outside_read", "file.insert_step", {"path": str(source)}, stage, "path"),
            ("outside_write", "file.export", {"path": str(denied_export), "format": "step"}, stage, "path"),
            ("outside_document_read", "inspect.measure", {}, private_doc, "document"),
            ("outside_document_write", "solid.box", {"length": 1, "width": 1, "height": 1}, private_doc, "document"),
        )
        expected_inventory = execute("document.list", {})
        for label, command, params, target, reason in cases:
            require_scope_refusal(lambda: execute(command, params, target, scoped=True), reason)
            assert execute("document.list", {}) == expected_inventory
            assert state(stage) == stage_state
            assert state(private_doc) == private_state
            assert not denied_export.exists()
            assert file_digest(design) == private_design_digest
            assert file_digest(source) == private_step_digest
            assert file_digest(allowed_source) == private_step_digest
            assert file_digest(exported) == exported_digest
            checks[label] = True

        execute("document.activate", {"document_id": active})
        after = execute("document.list", {})
        assert after["active_document_id"] == active
        assert after["start_page"] == initial["start_page"]
        originals = [row for row in after["documents"] if row["document_id"] in existing]
        assert originals == initial["documents"]
        assert len(after["documents"]) == len(existing) + 2
        for document, previous in existing.items():
            assert state(document) == previous
        checks["original_documents_preserved"] = True
        checks["protected_files_preserved"] = True
        evidence.update(status="passed", body_volume_mm3=geometry["bodies"][0]["volume_mm3"],
                        allowed_path_count=1, open_design_followed=False,
                        recovery_directory_exception=True, fixture_teardown_owns_cleanup=True)
    finally:
        (EVIDENCE / "solidcraft-scope.json").write_text(
            json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
        print("I055_SOLIDCRAFT_SCOPE", json.dumps(evidence), flush=True)
