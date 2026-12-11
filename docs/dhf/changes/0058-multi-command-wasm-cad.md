# I058 — Actual multi-command CBPF models through generic WASM execution (#167)

## Goal

Verify actual parameter, sketch and multi-body models through the generic I062 transport against the disposable SolidCraft desktop. This is a prerequisite for the ordinary user Run of authored source, not a new modeling interface.

## Change

Reuse the existing I054 host-owned stage and scoped connection for successive callbacks. A single fresh stage is created only on the first admitted callback, then the original active tab is restored. The actual engine response returns unchanged to the guest. The stage and connection belong to the host. A small fixed set of document-local commands is admitted by this test fixture only, independent of model, argument values and order. The production CAD effect policy remains unqualified. The guest never supplies a document identifier or folder grant.

The previous issue proposed an exact expected sequence handler. I062 now provides generic transport; compare the actual command sequence with the existing pinned connector fixtures *after* Run. Never make that sequence a runtime authorization condition. Preserve the existing one-shot fixture regression using the same stage helper.

## Verification

- Use the exact pinned parameter_box, sketch_plate and independent_bodies sources; inspect all three with actual SolidCraft replies.
- Parameter box: five user parameters 60/3/54/10/2, one closed 30,780 mm³ solid, bounds [-27,-28.5,-5] to [27,28.5,5].
- Sketch plate: no solid bodies; named Plate sketch with three profiles.
- Independent bodies: two closed bodies 24,000 and 3,000 mm³ with independent expected bounds.
- Check command sequence after completion (6, 5 and 2 callbacks), compare actual returned body names, source bytes, exact pre-existing document inventory, revisions, geometry and original active tab. The Python reference client independently checks measurement, parameter and sketch observations.
- Invalid source, premature command and a forbidden command after a real write are refused; even if Python catches refusal, Run fails and never publishes. Partial stages remain in the disposable desktop; no cleanup or rollback claim.
- Keep existing I054 tests, no new dependency, task or workflow; exact guest digest, both platforms. No production authorization or external agent launch.

## Status

Implementation and qualification pending.
