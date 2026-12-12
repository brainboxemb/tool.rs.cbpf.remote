# I030s — Document-owned configuration, sheet and material commands (#102)

## Goal

Verify that the isolated CBPF execution engine can create and inspect document-owned configuration, sheet rules and materials in SolidCraft without changing earlier designs or granting file access.

## Change

Reconcile the test-only candidate from [#193](https://github.com/brainboxemb/tool.rs.cbpf.remote/pull/193) with current DEV and the separate engine build. The current CBPF S139 examples configured_body, sheet_blank and presentation have identical source blobs to those used by the earlier test. Run the exact pinned guest and sources against SolidCraft 0.61.0. Use the existing host-owned background tab and explicit empty-folder scope. Extend only the fixture command set. Do not change production command admission, runtime, application code, or agent authority.

## Acceptance

| Source | Expected geometry | Expected independent observations |
| --- | --- | --- |
| configured_body | One closed body, 6400 mm³ | Active Medium configuration, two rows, size_mm values 80 and 60 mm |
| sheet_blank | One closed body, 6400 mm³ | Forge Sheet rule, thickness 2 mm, bend radius 2 mm, K-factor 0.44 |
| presentation | One closed body, 1000 mm³ | PETG prototype, density 1.27 g/cm³, mass 1.27 g, assigned color #B80D0A |

Require the specified callbacks, actual measurements and document metadata from the disposable desktop. Preserve the active original document, previous revisions and geometry, original configuration/material/rule state and all source files. Reject missing or inconsistent evidence. Keep existing negative tests and scope tests.

Run the engine-only checks on Linux and Windows; the ordinary product must not depend on these results unless shared requirements fail. Preserve current CI selection and deadlines initially. Earlier test run [48814583299](https://github.com/brainboxemb/tool.rs.cbpf.remote/actions/runs/48814583299) passed on both platforms with the previous source/backend; the live fixture took 59.360 s and 80.453 s respectively. The old branch's combined-job deadline adjustment is not copied into the separate build. If the current fixture exceeds a ceiling, inspect actual measurements before changing it.

## Status

Test-only candidate. No production authorization change or isolated product release. The original source review and earlier evidence remain in #193; this change requires actual tests with S139 and 0.61.0.

## Measured Windows fixture correction

The first S139 run 48971624320 passed the expanded live fixture on Linux in 76.465 s. Windows completed guest validation, command probes and fixture compilation, then the aggregate live fixture reached the 120 s process ceiling (120.047 s, exit 124). The unexpanded Windows engine fixture in run 48969557722 took 96.157 s. The added three model cases and inspection are part of the same test process. Restore the earlier 180 s fixture ceiling on Windows only; Linux retains 120 s. This is a finite test-process ceiling, not a product deadline or a result claim. Keep the existing outer job limit, actual guest/command limits, all checks and source identities. Emit model/section completion markers before the final aggregate evidence so a future timeout identifies progress. No retry of an uncertain CAD write.
