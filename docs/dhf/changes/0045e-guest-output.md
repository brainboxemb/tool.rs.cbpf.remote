# I045e — Preserve model output in the isolated engine (#233)

## Goal

Retain model messages for the existing Output panel when the isolated product is integrated. Preserve the existing geometry result, guest import boundary, cancellation and separate Standard build.

## Change

Reuse the bounded output collector from the earlier #187 experiment in the trusted guest setup. Capture stdout and stderr together in guest memory. Keep the first 4096 Unicode characters, followed by a fixed truncation marker only if the limit was exceeded. A fresh evaluation starts with no retained output. Successful execution returns the text and a truncation flag in the existing result buffer, not through an additional host import. Host checks the exact shape and limit, then projects separate diagnostic text and truncation status; the existing backend/body result is unchanged. Diagnostics are untrusted model text, never permission or a successful CAD observation. Failed evaluations retain the current error reporting; no streaming or partial-output promise.

## Acceptance

- Actual guest with no output has an empty diagnostic; stdout/stderr and Unicode are retained in order.
- Exactly 4096 characters remain untruncated; longer output retains only the prefix and fixed marker. Verify host rejects missing, non-string, inconsistent and oversized fields.
- A subsequent execution has a fresh collector; valid/invalid source and exact IR are unchanged. Existing cancellation, refusal, capability and real SolidCraft checks remain.
- Require fresh evidence from the exact guest identity on Linux and Windows. No ordinary application integration or admission changes.
