# I016b — Run a trusted CBPF file in SolidCraft (#42)

## 1. Purpose

Forward the actual CBPF native command to SolidCraft and verify the resulting geometry independently.

## 2. Change and requirements

The execution library loads the source and handles native callbacks. The application owns the supported-operation policy, fresh target document and measurement. The connection service remains the sole socket owner.

The historical CLI accepts an explicit interpreter and CBPF checkout for this pilot. These are not current distribution requirements and are superseded by I023.

Load the source before creating a document. On the first permitted new solid.box request, create a separate empty unsaved tab and attach the host-owned document ID. Reject unknown operations or unsafe targets. Pass native arguments unchanged. On failure, stop without retrying or automatically deleting a partial tab. On success, inspect and activate only the new document.

## 3. Acceptance criteria

- Mock tests cover target creation, invalid source, unsupported commands, uncertain writes and no fallback.
- The real absolute_box model produces one closed 24,000 mm³ body with bounds [-30,-20,20]–[30,20,30] mm and the expected body identity.
- Independent checks confirm original geometry, revision and document inventory are preserved. Invalid/unsupported source creates no tab.
- The actual Linux and Windows desktop checks and earlier fixed-box tests pass.

## 4. Status and verification history

Historical real-model pilot. See [I016-02](../reports/I016-02.md). It did not approve external CPython for product delivery.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0016b-real-model.md).
