# Changelog

Meaningful changes to CBPF Remote, newest first. Development changes are
recorded under Unreleased until an actual versioned release is published.

## Unreleased

### Added

- Desktop workbench with independent Python editor tabs, line numbers, dirty-state handling, file and folder navigation, and recent files and projects.
- Connect directly to a running local SolidCraft desktop. Run trusted local CBPF source into a separate CAD document; inspect confirmed parameters and apply numeric edits in a new CAD tab. Browse retained Run and Apply observations and communication diagnostics.
- Integrated CBPF API reference matched to the exact embedded source, with search, signatures and examples.
- Project pane with single or named targets, YAML descriptor editing and synchronized graphical settings. Opening or switching Python tabs selects the associated project and exact target without running code. Dirty project switches offer Save, Discard or Cancel.
- Automatic third-party license inventory for Standard builds, bound to the executable hash. Preserve upstream license notices.

### Changed

- Embedded CBPF updated to step S157, including the direct Hole entry behavior that delegates drilling direction and entry validity to SolidCraft. The API reference is updated with the same source revision.
- S155 adds `Shape.draft(angle_deg, *, faces, neutral_plane, pull=None)` for selected cardinal planar faces. S156 also supports straight named profile segment selectors for direct one-sided extrusions, including inclined flanks on an offset plane. Rotated neutral planes and curved or rounded contours remain unsupported. S157 adds immediate applied drafted-tool join linear rows and YZ mirroring of an applied drafted cut together with its own immediate linear row. These cases are start-aligned, unreversed and without omissions; broader Draft repetition remains unsupported.
- Standard workbench and isolated WASM engine are built and tested independently. Standard includes embedded RustPython and CBPF without a separate runtime installation.
- Remote-owned source is MIT licensed; third-party components retain their own licenses.

### Known limitations

- Configured project imports and named target execution are not yet enabled. Project navigation does not grant execution authority.
- Agent-originated or unknown-provenance source is not permitted in ordinary trusted-local execution. Autonomous Assistant execution remains unavailable; isolated engine testing is not a claim that the isolated workbench is released.
- SolidCraft Desktop exact world-ray responses differ from headless results. Point-selected operations requiring exact face membership may still fail.
- Public binary redistribution review and manual product acceptance remain open. No versioned public binary release has been published.
