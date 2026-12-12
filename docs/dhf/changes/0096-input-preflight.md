# I096 — Capture model input before Apply reads CAD (#259)

## Goal

Read and validate the exact model source once before the shared Run/Apply owner sends any CAD request. This is a prerequisite for project source admission, not a new origin decision.

## Change

Move the existing `ModelSource::read` before the optional Apply parameter pre-read. Reject an empty source, a NUL in filename/source, a missing or invalid file, or source exceeding the existing bound with a source diagnostic and no new CAD document. Retain the same captured filename and source for execution; do not reread it after pre-read. Preserve existing stale Apply checking, deadlines, callback dispatch and document scope. CLI connection and smoke modes are not changed. The current source-origin policy remains unresolved; no new execution permission, project import support or isolated fallback is introduced.

## Tests

- Use the existing TCP stub and Apply draft to submit invalid text, invalid filename, oversized source and a missing file; assert zero model-owned CAD requests and clear source errors. Verify the Run rejection on the same connection.
- Keep the existing stale-Apply test (three read requests, no write) and ordinary model tests unchanged.
- Build/test and actual Standard GUI/CAD checks on Linux and Windows before integration. No change to WASM or its test scope.
