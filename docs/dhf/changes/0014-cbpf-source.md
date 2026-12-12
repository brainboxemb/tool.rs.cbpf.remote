# I014 — Load real CBPF source (#37)

## 1. Purpose

Prove that the independent execution candidate can load actual CBPF source and reproduce its ModelIR.

## 2. Change and requirements

Use pinned CBPF S125 source and its `absolute_box` example. The adapter loads the actual library, verifies its source location, and calls `Forge().load_model(...).to_dict()`. Model source is input data, not a second geometry implementation.

Compare the complete IR against the upstream reference, including exact numeric values independent of integer/float JSON encoding. Use a second Box and an invalid source fixture. Keep the historical 4,096-byte limits.

Integrate a separate `cbpf-source` task that acquires the pinned checkout only when required. Split execution source into directories by actual responsibility, without changing its public contract.

## 3. Acceptance criteria

- The imported CBPF library matches the pinned checkout.
- The complete reference IR matches; the second model succeeds, invalid source fails and a later valid run recovers.
- The standalone package remains independent of transport and GUI.
- Record acquisition, import, model load, serialization, total time and output size. Qualify the integrated source task on both platforms.

## 4. Status and verification history

The first comparison exposed numeric JSON representation differences; the reference comparison was corrected without a geometry tolerance. See [I014-01](../reports/I014-01.md). This is source loading, not CAD execution or product interpreter selection.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0014-cbpf-source.md).
