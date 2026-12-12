# I088 — Preserve model filename in isolated validation and Run (#241)

## Goal

Use the captured model filename in isolated CBPF validation and Run, so diagnostics and `__file__` refer to the correct editor source. A filename is a label, not a file grant.

## Input and behavior

Keep the current one-shot source reservation and guest entry points. The host writes a little-endian u32 filename byte length, the UTF-8 filename bytes, then UTF-8 source bytes. Limit the filename to 4096 bytes and the source to 128 KiB, both nonempty and without NUL. The guest checks the same boundaries before initializing Python. The maximum reservation is the sum of those limits plus four bytes. Do not construct Python code from the filename. Set it in the guest scope and call Forge.load_model with that value. Existing source-only callers use `<model>`; named methods support the later application integration. Host and guest are rebuilt together; the private input layout is not a public compatibility protocol.

## Acceptance

- Unit checks cover exact boundary, missing/zero/oversized length, invalid UTF-8, NUL and truncated input. A host-side rejection reaches no callback.
- Actual zero-import validation and execution guest retain identical IR for the named model and return a source-linked runtime diagnostic. Check `__file__` including spaces and Unicode. Run returns the same geometry observation; validation and invalid input produce no CAD traffic. A subsequent source-only evaluation uses `<model>`.
- Existing imports, memory, fuel, deadline, output, cancellation and callback limits remain unchanged. No ambient filesystem, project import, new grant or product variant change. Verify both platform engine jobs.
