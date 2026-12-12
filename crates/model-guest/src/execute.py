# Actual pinned CBPF backend. No duplicated modeling or command translation.
from cbpf.backend.solidcraft import EmbeddedConnector, SolidCraftBackend
from _remote_command import call

forge = Forge()
forge.configure_backend(SolidCraftBackend(connector=EmbeddedConnector(call)))
with forge:
    design = forge.execute(model)
result = json.dumps(
    {"backend": design.backend, "bodies": list(design.created_bodies),
     "diagnostic": _remote_output.result(),
     "diagnostic_truncated": _remote_output.truncated},
    allow_nan=False,
)
