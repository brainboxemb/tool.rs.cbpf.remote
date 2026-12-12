# I057 — Host-owned document scope in the Rust control client (#165)

## Goal

Send an admitted document-local CAD command with the backend scope verified in I055. Do not silently use the active SolidCraft document or the unrestricted trusted-local transport path.

## Change and requirements

Add a separate method on the existing authenticated Connection. The caller supplies the host-selected document identifier, command, argument object and deadline. The method always builds the following request parameters itself:

```json
{
  "command": "<admitted command>",
  "params": {},
  "document": "<host-owned target>",
  "allow_paths": [],
  "design_folders": [],
  "allow_open_design": false
}
```

This first step grants no external folders. Reject invalid or secret-bearing target identifiers, non-object command parameters and reserved document/scope keys in the parameter object before sending. Keep modeling parameters and result values unchanged; the method does not implement CBPF geometry or parameter validation. Existing unrestricted trusted-local calls remain unchanged. Preserve exact request identity, connection authentication, deadline, refusal/uncertainty classification and no retry.

SolidCraft adds the recovery directory even with an empty folder list. A saved design outside this scope is refused; another unsaved document can still be explicitly targeted. The host must enforce its own exact document ownership, authorize command effects, and restrict guest input before calling this method. The method is a transport mechanism, not a sandbox, and does not accept a session grant or token from the guest. The current change does not wire it into a production Run or Assistant.

## Verification

| Test | Expected |
| --- | --- |
| First and subsequent admitted requests | Exact target and empty scope fields in the request envelope; authentication only on the first request; unchanged CAD parameters. |
| Invalid target / non-object arguments / reserved scope keys | NotSent; no request or ID consumed; a subsequent valid request is the first transmitted request. |
| Definitive backend refusal | Refused; no retry. |
| Backend reports running | PossiblySent; no retry or claim of cancellation. |

Run existing transport and actual desktop regression on Linux and Windows before integration. Actual scope fixture evidence belongs to I055. The live WASM fixture will adopt this entry point after integration. No production authorization, cancellation, publication or cleanup claim in I057.
