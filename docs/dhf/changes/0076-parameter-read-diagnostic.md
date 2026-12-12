# I076 — Parameter read mismatch diagnostics (#195)

## Goal

The reported parameter-read failure is currently described by one message for several independent conditions. Make a future occurrence actionable without weakening the stable-document rule or changing CAD behavior.

## Change

Distinguish a missing target, a target-document mismatch (before and/or after the read), a missing or invalid revision and a changed numeric revision. Include numeric before/after revisions when both are valid; do not dump arbitrary document identifiers, parameter contents or raw transport responses. Retain the same fail-closed checks and no retry, especially for Apply. Preserve existing message prefix for recognition.

## Tests

Verify equal revisions and target pass; wrong document before/after, absent/invalid revision, changed revision and empty target all fail with distinct diagnostics. Verify existing draft/Apply checks and ordinary actual desktop workflows still pass. This does not claim to reproduce or fix the reported installation-specific failure.

## Status

Candidate; no release or promotion.
