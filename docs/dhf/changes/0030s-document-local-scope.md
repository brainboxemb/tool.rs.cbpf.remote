# I030s — Qualify document-owned configuration, sheet and material commands (#102)

## Goal

Remove confirmed compatibility gaps in the ordinary CBPF model Run path without expanding external resource authority.

## Source review

Pinned CBPF revision 543063d153e0 emits configuration commands, sheet rule creation and document material creation. The current Remote scope rejects these. SolidCraft v0.57.0 engine implementations store configuration rows/rules, sheet rules and custom physical materials in the current design (cmd/config.rs, cmd/sheet.rs:1529-1605, cmd/materials.rs:229-240). This is evidence for a targeted correction, not proof of production isolation.

## First slice: independent staged WASM verification

Use the existing pinned guest and the disposable live CAD fixture. Add the pinned configured_body and sheet_blank examples, and a small public CBPF custom material source. Forward the reviewed document-local fixture commands with the existing explicit empty folder envelope and a host-owned background tab. The fixture still refuses unrelated document, application and file commands. Do not expand production scope until this evidence is available.

## Expected results

- Configured body: one closed body, volume 6400 mm³, table active Medium with Medium and Small rows and size_mm values 80 and 60 mm.
- Sheet blank: one closed body, volume 6400 mm³, document-owned Forge Sheet rule with thickness 2 mm, bend radius 2 mm and K-factor 0.44.
- Custom material: one 10 × 10 × 10 mm body, volume 1000 mm³, density 2 g/cm³, mass 2 g, assigned fixture material.
- Independent inspection of target state; preserve original active document, every previous document revision and geometry, and original configuration/material/rule state. Source files unchanged. No file write by guest.

## Acceptance and integration

The actual pinned WASM guest must execute the three models. Record requests and actual independent observations in live CAD evidence and require the new evidence in the verifier. These fixture tests do not qualify the production command grant. After I045b qualification, reconcile the narrow production scope correction and run the same representative source through ordinary Run on both platforms. Keep agent-origin execution disabled. No new dependencies, runtime, geometry translation or per-model product dispatch.
