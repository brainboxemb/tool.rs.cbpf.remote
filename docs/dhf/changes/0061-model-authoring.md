# I061 — Restore previous scoped model authoring tools (#174)

## Goal

Restore the former Remote's model creation and editing tools for the Authoring mode. Use the existing document owner and verified reference, not a second model store or skills framework.

## Change

Adapt the old Remote's `model_access.rs` and `forge_model.rs` behavior. A grant covers the explicitly shared current model and models created by that session. Model identifiers are canonical opaque `model-N` values. No file path or other document is authorized.

| Tool | Input | Result |
| --- | --- | --- |
| model_list | empty object | summaries of only authorized existing models |
| model_read | model_id | exact source and current revision |
| model_create | name, source, request_id | new named unsaved model; repeating request_id retrieves original without reapplying |
| model_update | model_id, revision, source | replacement at exact expected revision; no file save or CAD |
| api_index / api_lookup | existing I060 arguments | existing verified reference |

Use the same model name, request ID, JSON size and creation count bounds as the previous Remote. A create does not select a different tab; it creates a named unsaved model in the existing editor (dirty when the source differs from the empty saved buffer). Replacing a pristine placeholder with an opened file allocates a fresh ID rather than reusing the placeholder's grant. The visible single-tab behavior is unchanged. The owner records Agent origin; edits preserve restrictive origin. An identical update to a previously unknown-origin model invalidates old captures. Closing a model never reuses its identity. Revocation prevents further tools, including reference access. A user controls eventual save and local Run.

## Verification

- Authorized list/read/create/update, replay, stale revision, closed model, wrong ID, malformed and oversized arguments, creation limit and revocation.
- Existing unrelated source, active tab, saved file and CAD remain unchanged; tests call no CAD or filesystem grant.
- Verify API discovery through the same I060 catalog; no duplicate model data, reference artifact, or execution interface.
- Both platforms; external Assistant launch still blocked. I045b, contained provider integration and actual local WASM Run remain prerequisites for product enablement. Model validation is a separate follow-up using I052.

## Status

Stage A provenance tracking is integrated. Focused qualification pending. No production Assistant grant.
