# I019c — Independent build image maintenance (#56)

## Goal

Build or publish a Remote dependency image only when its input contract changes, independently from ordinary application CI.

## Design

A separate trusted DEV workflow selects recipe, Docker context, Cargo manifests and lock, toolchain/Cargo config or build-script input changes; manual dispatch can request a rebuild. No PR or ordinary product source trigger. Compare exact tracked input blobs to the qualified image pin. Skip when identical unless a manual rebuild is explicitly requested. Use the existing environment module for selection and candidate pin generation, without installing project wheels. Build and push an immutable candidate by checkout SHA, then pull by returned digest on a fresh runner and run actual Cargo build/test offline with mounted source. Check compiler-artifact fresh flags: only workspace packages may compile during the ordinary build. No SolidCraft, GUI download or CBPF checkout. Produce a candidate image.json artifact only after successful qualification. The reviewed pin is a separate commit; failed or missing publication keeps native fallback. Do not write package credentials into the build context or container.

Native Windows and all CAD verification remain unchanged. The production CI path never constructs the image. Publishing does not silently qualify a changed app or stable release.

## Acceptance

Unit tests prove exact input match/no build, missing/stale pin/rebuild, immutable digest pin generation and invalid reference refusal. Verify the actual maintenance workflow on a trusted temporary branch before enabling DEV trigger; no untrusted PR publication. Record image construction/push/pull, fresh artifact proof, real test result and candidate pin identity. Do not automatically replace the existing qualified digest merely because a repeated build is successful.
