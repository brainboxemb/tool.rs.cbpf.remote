# I095a — Retest Bracket after CBPF delegates drilling (#253)

## Purpose

Verify the maintainer-approved CBPF Change 0420 with the unchanged
catalog Bracket on actual Windows and Linux SolidCraft 0.61.0 Desktop.
Keep I095's old-source failure and minimal ray mismatch evidence in its
existing draft. Do not edit that branch or change Remote DEV or MAIN.

## Change and scope

This separate draft uses the existing Standard executable and control
fixture from current Remote DEV. Pin CBPF to the tested DEV revision
ddf39ffbc533d4d5cf8a1aff35ed95e0ce7fe17b and copy the matching generated
reference without edits. Keep the existing SolidCraft 0.61.0 release
and RustPython pin. The CBPF operation now delegates inferred absolute
drilling directly to SolidCraft, without a preliminary ray query.
No Remote production code, command authority, delivery or build
architecture change is proposed.

Use the exact original Bracket model from I095 (blob
add45b8c4f874012148e0a9455dcd1916db3d7fd). Run it once in the existing
disposable desktop fixture. Verify its measured closed body, independent
volume/bounds, two Ø8 cylinder axes, and exact point classifications
through each bore and neighboring material. Save and reopen a copy in
the disposable fixture, edit width and hole diameter and verify the
independently expected new volume and centers. Keep previous documents
and source unchanged. Retain the old view.pick response as diagnostic
evidence only; the generic ray contract remains unresolved separately.

## Acceptance

- Exact CBPF submodule, ci.yml and reference provenance agree with the
  permanent CBPF build manifest.
- Real Standard Linux and Windows executable tests, including unchanged
  Bracket, existing control checks and saved parameter edits.
- Both bores are verified by actual SolidCraft geometry, not viewport
  response relabeling or approximate inference. No retry on failure.
- Preserve I095's old failing ray-parity evidence. A successful Bracket
  is not proof of ray parity or Boss support.
- Draft only, no integration or release until the applicable Remote
  owner review and complete tests. No new milestone or runtime upgrade.
