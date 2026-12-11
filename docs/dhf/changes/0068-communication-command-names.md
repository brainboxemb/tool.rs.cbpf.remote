# I068 — Accurate Communication command names (#195)

## Goal

Replace the hardcoded operation-name whitelist and anonymous action numbers in the workbench Communication panel. Show the actual command sent to SolidCraft and the application action that submitted it.

## Change

Use bounded, syntactically valid command identifiers from the existing transport request. Reject labels containing the control token or invalid/oversized identifiers. This changes trace presentation only, not command admission or execution. Use fixed application action labels with their existing IDs. Preserve bounded retention, refusal/uncertain status, and request timing. Do not retain request arguments or response payloads in this slice. Later explicit payload inspection needs its own credential redaction and storage bounds.

## Verification

Trace tests include sketch, pattern and parameter commands, unknown well-formed command identifiers, invalid labels and token redaction. Worker tests check named Connect/Check and request correlation. GUI report must show actual names and distinguish Run from Apply. Existing real CAD checks remain unchanged. No new dependency or protocol.

## Status

Candidate only. Reconcile with I059 transport and I066 dispatch before integration. Actual qualification required.
