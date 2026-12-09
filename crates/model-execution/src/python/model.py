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
start = time.perf_counter()
model = forge.load_model(model_source, filename=model_filename)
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
