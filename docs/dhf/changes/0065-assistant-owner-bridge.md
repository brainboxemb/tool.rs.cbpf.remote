# I065 — Assistant owner bridge

## Scope

Adapt the previous Remote `src/mcp_bridge.rs` bounded owner queue to the current document owner and I061/I063 model grant. The transport must never own an Editor, filesystem or CAD connection. One grant creates one transport handle; replacing or revoking the grant invalidates all old requests and replies. The owner polls at most one call at a time; expiry, cancellation and workbench guards are checked before dispatch. A reply lost after a committed edit is not a rollback. Use the existing request/revision semantics to reconcile it.

## Verification

- Exact catalogue and scoped create/read/update/validate through the owner queue.
- Bounded queue and request size, no blocking on owner polling, stale handles and dropped/expired requests cannot mutate the editor.
- Guarded updates, explicit revisions, origin tracking, unrelated tabs and saved files unchanged.
- Preserve the existing editor Undo/Redo path for user and agent updates, including background tabs.

No network listener, process launch, new dependency or production grant in this change. I045b, actual isolated Run and provider containment are separate mandatory prerequisites. Linux and Windows qualification required.
