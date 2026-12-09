# I019b — Use prepared images for ordinary Linux CI (#52)

## 1. Purpose

Reuse a qualified dependency image for ordinary application builds without constructing it or acquiring SolidCraft during those builds.

## 2. Change and requirements

Identify the image by immutable digest and the exact tracked inputs: recipe, context exclusions, Cargo manifests and lock, toolchain and other build inputs.

Use the image only for Linux build scopes without actual CBPF source, GUI, CAD or performance tasks. Missing or stale pins fall back to native builds; malformed pins fail validation. Bind the selected digest into the plan and validate it on the runner.

Mount the real checkout and use offline Cargo through the existing CI module. Respect the target-directory override and upload the actual compiled executable. Small standalone checks, Windows and full native qualification remain separate.

## 3. Acceptance criteria

- Selection tests verify exact input identity, safe fallback and excluded scopes.
- Both platforms pass the changed workflow's native desktop regression.
- A separate ordinary source change pulls the pinned image and passes actual build, test and CLI without SolidCraft or external recompilation.
- Record transfer, startup, Cargo and total feedback times. Image construction and publication remain independent.

## 4. Status and verification history

Prepared CI was integrated. An initial missing toolchain identity caused safe native fallback and was corrected. See [I019b-01](../reports/I019b-01.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0019b-prepared-ci.md).
