# I019c — Maintain the dependency image separately (#56)

## 1. Purpose

Build and qualify a new dependency image only when its input contract changes.

## 2. Change and requirements

Use a trusted DEV maintenance workflow triggered by changes to tracked image inputs or explicit manual rebuild requests. Do not build or publish images on ordinary application changes or untrusted PRs.

Publish a candidate identified by checkout and immutable digest. A separate fresh runner pulls the candidate, mounts real source and runs locked offline Cargo. Verify that only workspace packages need compilation.

Produce a candidate pin only after qualification. Review the pin in a separate change before selecting the image. Keep the existing pin or native fallback when maintenance fails. Never include registry credentials in the image.

## 3. Acceptance criteria

- Unit tests cover unchanged inputs, missing/stale pin, digest identity and invalid references.
- The maintenance workflow publishes and independently qualifies the exact candidate with real build/test evidence.
- Record image construction, push, pull and dependency reuse. No ordinary application build reconstructs an image.
- Windows and real CAD qualification remain separate.

## 4. Status and verification history

Historical maintenance integration. See [I019c-01](../reports/I019c-01.md) and [I019c-02](../reports/I019c-02.md). Image qualification alone does not qualify a product release.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0019c-image-maintenance.md).
