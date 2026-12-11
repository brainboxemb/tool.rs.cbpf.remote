# Actual CBPF backend and host callback; no duplicated CAD translation.
import sys
import time
from pathlib import Path

if cbpf_source is None:
    # Production imports come from the RustPython frozen-module registry.
    import _imp
    assert _imp.is_frozen("cbpf")
    sys.path.clear()
else:
    root = Path(cbpf_source).resolve()
    sys.path.insert(0, str(root / "src"))
start = time.perf_counter()
import cbpf
from cbpf.forge import Forge
from cbpf.backend.solidcraft import EmbeddedConnector, SolidCraftBackend
import_ms = (time.perf_counter() - start) * 1000
if cbpf_source is not None:
    assert Path(cbpf.__file__).resolve().is_relative_to(root / "src")

forge = Forge()
forge.configure_backend(SolidCraftBackend(connector=EmbeddedConnector(call)))
def load_project(forge, config):
    """Use CBPF's own ordered glob/import API on a bounded local source snapshot."""
    import hashlib
    import json
    import os
    from tempfile import TemporaryDirectory

    root = Path(config["root"]).resolve(strict=True)
    directory = Path(config["directory"]).resolve(strict=True)
    if not root.is_dir() or not directory.is_dir() or not directory.is_relative_to(root):
        raise ValueError("Project directory is outside the selected workspace")

    patterns = config["patterns"]
    if len(patterns) > 128:
        raise ValueError("Too many project import paths")
    absolute = []
    for pattern in patterns:
        relative = Path(pattern)
        if relative.is_absolute() or relative.drive or not pattern:
            raise ValueError("Expected a relative project import path")
        candidate = Path(os.path.normpath(str(directory / relative)))
        if not candidate.is_relative_to(root):
            raise ValueError("Project import path is outside the selected workspace")
        absolute.append(str(candidate))
    # CBPF already implements sorted glob expansion and ordered de-duplication.
    forge.set_import_paths(absolute)
    directories = forge.get_import_paths()
    if len(directories) > 128:
        raise ValueError("Too many resolved project import directories")
    for folder in directories:
        if not folder.is_relative_to(root):
            raise ValueError("Resolved project import path is outside the selected workspace")

    buffers = {Path(path).resolve(): text for path, text in config["buffers"].items()}
    restricted = {Path(path).resolve() for path in config["restricted"]}
    digest = hashlib.sha256()

    def feed(data):
        digest.update(len(data).to_bytes(8, "big"))
        digest.update(data)

    feed(json.dumps([str(root), str(directory), patterns], ensure_ascii=True).encode("utf-8"))
    count = total = 0
    with TemporaryDirectory(prefix="cbpf-remote-imports-") as temporary:
        staged = []
        for index, folder in enumerate(directories):
            feed(str(folder).encode("utf-8"))
            destination = Path(temporary) / str(index)
            destination.mkdir()
            staged.append(destination)
            for path in sorted(folder.glob("*.py")):
                if not path.stem.isidentifier() or path.stem == "__init__":
                    continue
                if path.is_symlink() or path.resolve(strict=True) != path or not path.is_file():
                    raise ValueError("Project helper must be a regular file")
                if path in restricted:
                    raise ValueError("Project helper is not admitted for trusted local execution")
                if path in buffers:
                    data = buffers[path].encode("utf-8")
                else:
                    with path.open("rb") as stream:
                        data = stream.read(128 * 1024 + 1)
                count += 1
                total += len(data)
                if count > 512 or len(data) > 128 * 1024 or total > 8 * 1024 * 1024:
                    raise ValueError("Project helper snapshot exceeds its size limit")
                feed(path.name.encode("utf-8"))
                feed(data)
                (destination / path.name).write_bytes(data)
        fingerprint = digest.hexdigest()
        expected = config["expected_fingerprint"]
        if expected is not None and fingerprint != expected:
            raise ValueError("Project imports changed since Run; run the project again")
        forge.set_import_paths(staged)
        return forge.load_model(model_source, filename=model_filename), fingerprint


start = time.perf_counter()
project_fingerprint = None
if project_imports_json is None:
    model = forge.load_model(model_source, filename=model_filename)
else:
    import json
    model, project_fingerprint = load_project(forge, json.loads(project_imports_json))
load_ms = (time.perf_counter() - start) * 1000
with forge:
    start = time.perf_counter()
    design = forge.execute(model)
    execute_ms = (time.perf_counter() - start) * 1000
result = {
    "backend": design.backend,
    "bodies": list(design.created_bodies),
    "import_ms": import_ms,
    "load_ms": load_ms,
    "execute_ms": execute_ms,
}
if project_fingerprint is not None:
    result["project_import_fingerprint"] = project_fingerprint
