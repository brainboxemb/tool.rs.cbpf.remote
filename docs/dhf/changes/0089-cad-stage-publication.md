# I089 — Preserve the original CAD tab until a Run or Apply succeeds (#243)

## Goal

Keep the original CAD document active while the application builds a new unsaved result. A failed or cancelled model or failed parameter Apply must not activate its partial result as a successful document. This is shared host lifecycle work, not an execution admission change.

## Change

Read and check the captured source before any Apply pre-read. Capture the original document inventory and active identity before creating the stage. After a successful file.new with a distinct safe identity, restore the original active document if one exists, verify the expected original-plus-stage inventory and unsaved stage, and measure that stage is empty before the first model callback. All model callbacks remain explicitly targeted. From a start page with no active document, the new unsaved tab may remain active. Refuse inconsistent inventory or active identity.

Separate stage measurement and final activation. Verify the inventory and active identity immediately before publication and after activation. For Apply, measure the stage and independently confirm the parameter readback before publication. For ordinary Run retain the existing distinction between confirmed geometry and unavailable parameter readback: read the parameters after successful publication. Host owns lifecycle commands, no new model command. A concurrent external change causes refusal, not automatic restoration, tab closure, rollback or retry. A failed creation or lost reply may leave a visible partial tab; do not claim atomic desktop transactions or uninterrupted original activation during the file.new/restore exchange.

## Acceptance

- TCP stub checks order and exact activation targets, start page case, saved/extra stage or changed active document refusal, no publication on inconsistent readback. Missing/invalid captured source produces no Apply pre-read traffic.
- Actual Standard Run/Apply and existing parameter/geometry/document preservation checks pass on Linux and Windows. No widened authority, deadline increase or test relaxation. Retain the single shared application owner for the later isolated product.
