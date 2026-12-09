# Trusted test adapter; model source is provided as data.
import sys
import time
import json
from pathlib import Path

root = Path(cbpf_source).resolve()
sys.path.insert(0, str(root / "src"))
start = time.perf_counter()
import cbpf
from cbpf.forge import Forge
import_ms = (time.perf_counter() - start) * 1000

assert Path(cbpf.__file__).resolve().is_relative_to(root / "src")
start = time.perf_counter()
model = Forge().load_model(model_source, filename=model_filename)
load_ms = (time.perf_counter() - start) * 1000
start = time.perf_counter()
ir = model.to_dict()
encoded = json.dumps(ir, allow_nan=False).encode("utf-8")
serialize_ms = (time.perf_counter() - start) * 1000
result = {
    "ir": ir,
    "ir_bytes": len(encoded),
    "import_ms": import_ms,
    "load_ms": load_ms,
    "serialize_ms": serialize_ms,
}
