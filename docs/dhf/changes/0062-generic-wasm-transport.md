# I062 — Generic bounded WASM command transport for user Run (#176)

## Goal

Use the actual pinned CBPF execution guest through a generic caller-owned host handler. The runtime must not know a model's expected commands, sequence, geometry or document. This restores the former Runtime's generic behavior on the current independent implementation.

## Change

Refactor the existing I053/I054 dispatch and retain the one-shot probe as a test wrapper over the same implementation. No second interpreter, guest ABI, CAD schema or old Runtime dependency. The trusted caller supplies the handler; the handler owns authorization and bounds native I/O to the remaining deadline. The generic transport checks memory ranges, disjoint buffers, exact envelope, execution phase, bounded strict JSON, command token, call count and aggregate traffic. Use the existing 128 KiB request, 64 KiB reply, 15 s deadline, memory/fuel/epoch bounds and former Runtime's 1024 calls / 16 MiB aggregate exchange. Denial, oversize result, panic or deadline failure is sticky even if Python catches it. No retry. The epoch cannot interrupt a blocking native callback; the host must honor the deadline. Zero-import validation remains separate.

## Verification

- Existing I053 and I054 fixed fixtures and negative checks continue through the shared transport.
- Use actual pinned independent_bodies and parameter_box source and connector responses. Record callbacks, compare with fixture after execution; transport itself has no model-specific policy. Synthetic response tests are not CAD geometry evidence.
- Reject invalid buffers, phase, duplicate decoded keys, invalid tokens, exceeded count/byte limits and handler panic. A later fresh Run recovers.
- Both platforms; actual I054 live fixture unchanged. No production CAD capability, no Assistant enablement or publication claims. Integration of the ordinary Run owner is separate.

## Status

Implementation and qualification pending.
