# I030s — Qualify document-owned configuration, sheet and material commands (#102)

## Goal

Remove confirmed compatibility gaps in the ordinary CBPF model Run path without expanding external resource authority.

## Source review

Pinned CBPF revision 543063d153e0 emits configuration commands, sheet rule creation and document material creation. The current Remote scope rejects these. SolidCraft v0.57.0 engine implementations store configuration rows/rules, sheet rules and custom physical materials in the current design (cmd/config.rs, cmd/sheet.rs:1529-1605, cmd/materials.rs:229-240). This is evidence for a targeted correction, not proof of production isolation.

## First slice: independent staged WASM verification

Use the existing pinned guest and the disposable live CAD fixture. Add the pinned configured_body and sheet_blank examples, and the pinned presentation example. Forward the reviewed document-local fixture commands with the existing explicit empty folder envelope and a host-owned background tab. The fixture still refuses unrelated document, application and file commands. Do not expand production scope until this evidence is available.

## Expected results

- Configured body: one closed body, volume 6400 mm³, table active Medium with Medium and Small rows and size_mm values 80 and 60 mm.
- Sheet blank: one closed body, volume 6400 mm³, document-owned Forge Sheet rule with thickness 2 mm, bend radius 2 mm and K-factor 0.44.
- Custom material: one 20 × 10 × 5 mm body, volume 1000 mm³, density 1.27 g/cm³, mass 1.27 g, assigned PETG prototype material; explicit appearance #B80D0A.
- Independent inspection of target state; preserve original active document, every previous document revision and geometry, and original configuration/material/rule state. Source files unchanged. No file write by guest.

## Acceptance and integration

The actual pinned WASM guest must execute the three models. Record requests and actual independent observations in live CAD evidence and require the new evidence in the verifier. The existing real-CAD fixture budget is provisionally raised from 120 to 180 seconds and its outer Linux budget from 300 to 420 seconds for the added cases; these are finite test ceilings, not performance targets. No checks removed. These fixture tests do not qualify the production command grant. After I045b qualification, reconcile the narrow production scope correction and run the same representative source through ordinary Run on both platforms. Keep agent-origin execution disabled. No new dependencies, runtime, geometry translation or per-model product dispatch.

## Second slice: ordinary WASM Run

The isolated Linux fixture passed in #193, commit 115f74c8278a, job 150072430671. Keep that evidence separate. Prepare the dependent product candidate on the exact I045b head 05b5a554b0dd without interrupting its active Windows qualification. No merge before I045b acceptance and this candidate's required checks.

Allow the audited configuration command family and document-owned sheet.manage_rules and material.create. Preserve the existing explicit target, empty-folder envelope, authority-field refusal and external effect restrictions. Do not expand drawing, application, file, link, plugin, personal-library or material edit/delete authority. This is not an agent grant.

Run the three original pinned example files using the ordinary --run-model entrypoint and the exact relocated single executable. Inspect model-specific metadata and actual geometry independently, verify original document state and all earlier revisions/geometry, and require a formal report case. No source-specific dispatch or fallback. Correct the aggregate Linux fixture timeout from 300 to 420 seconds as measured in #192; keep individual limits and all existing checks. This candidate is not the active I045b build.
