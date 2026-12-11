# I060 — Restore existing Assistant API reference tools (#169)

## Goal

Restore the former Remote's API discovery and lookup behavior using the current verified CBPF catalog. Do not introduce a new skills framework.

## Change

Adapt the old `forge_reference.rs` and `model_access.rs` reference tool behavior to I033's existing Catalog. Do not parse a second copy of the artifact or bypass its revision check. The initial adapter is exercised in tests only; no external agent connection, model edits, Run, or CAD permissions are enabled. Restore the former role guidance and other model tools in later integration slices after the corresponding prerequisites are available.

| Tool | Input | Output |
| --- | --- | --- |
| api_index | category=index or exact category identifier | Verified CBPF revision and category inventory or bounded operation summaries |
| api_lookup | Stable operation ID, exact public symbol or owner-qualified name | Exact reference entry, including syntax and source examples, or ambiguous candidates |

Use the old 24 KiB response bound. Invalid queries, unknown categories/names and oversize responses return explicit errors. Omit example expected IR and evidence paths, as in the old Remote. Do not assert that a reference operation is supported by the current execution engine.

## Verification

- Discover every category and exact entry ID in the pinned artifact; check exact syntax, examples and identity, owner-qualified and ambiguous symbols.
- Reject invalid/unknown queries and mismatched reference identity. Never access a filesystem path or CAD connection.
- No changes to the existing Assistant launch refusal, native admission, or reference browser.

## Status

Implementation and focused Linux/Windows qualification pending. This change alone does not deliver authoring mode.
