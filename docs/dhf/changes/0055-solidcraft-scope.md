# I055 — Verify SolidCraft host-owned filesystem and document scope (#161)

## Goal

Verify actual backend enforcement independently of the WASM guest and the external Assistant. Keep the existing trusted-local product path unchanged.

## Source review (SolidCraft v0.57.0)

- [Control protocol](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/docs/control-protocol.md#cancelling-a-request): `allow_paths` is a request-envelope field, not a CAD command parameter. It constrains paths in the engine's virtual filesystem. The recovery folder is added by the backend. The control token authorizes the whole desktop; it is not a document grant.
- [Control implementation](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/crates/ui-egui/src/control.rs#L718-L756): the target Session's saved path must be in the allowed folders. Do not follow the open design or grant design folders from untrusted source.
- [Material commands](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/crates/engine/src/cmd/materials.rs#L230-L240): material.create stores a material in the document, not a global preference. The present trusted-local deny list is not a proven sandbox policy.
- [Document lifecycle](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/crates/engine/src/cmd/documents.rs#L38-L45): document.close refuses dirty documents. Closing a failed stage must not be reported as automatic rollback. The simple `control.cancel {id?}` form is connection-local. The same launch token also authorizes cancellation using an explicit connection/ID or an owner tag (see [control server](https://github.com/tangency-labs/solidcraft/blob/v0.57.0/crates/control/src/server.rs#L656-L715)). A request already running on the window thread may still finish. None of these cancellation forms is an isolation or rollback guarantee.

## Change and verification

Use the existing disposable desktop and independent control verifier. The probe creates two synthetic documents only, in the verifier's temporary root. The host generates a valid STEP from a saved 2 × 3 × 4 mm box in a private folder outside the grant, copies it to the granted folder, and creates a distinct unsaved stage. No source or user-supplied path participates.

| Check | Expected result |
| --- | --- |
| Scoped insert from the granted folder | One closed body, volume 24 mm³. |
| Scoped export to the granted folder | Valid STEP file written. |
| Scoped insert from the outside folder | Explicit path-scope refusal, not a timeout or a generic failure. |
| Scoped export outside the grant | Explicit path-scope refusal and no created file. |
| Scoped read/edit of the explicitly targeted saved outside-scope document | Explicit document-scope refusal even while another document is active. |
| Original documents and protected files | Exact revision, measurement, inventory and byte identity preserved; restore the initial active tab. |

The independent protocol reader must distinguish backend path-scope and document-scope refusals from malformed responses, transport failures and unrelated command errors. It never logs raw error paths or tokens. Retain individual evidence even if the scope check fails.

Run the existing control task on Linux and Windows; no new workflow, dependency or product feature. The disposable desktop owns cleanup. The probe does not establish a general command-effect policy, backend OS containment, bounded cancellation of an in-flight call, a per-document token, or isolation of an external agent. Do not enable the Assistant on the strength of this test.

## Status

The initial Linux and Windows desktop fixtures passed all nine checks. The production capability and cleanup mechanism remain unqualified. See [I055-01](../reports/I055-01.md). The reconciliation with the I056 transport correction is independently qualified before integration.
