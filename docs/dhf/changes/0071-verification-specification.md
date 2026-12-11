# I071 — Functional block verification (#192, #195)

## Goal

Establish a reviewed test specification before further product or CI changes. Each functional block must have a clear build dependency, inputs, expected observations and focused tests. The actual Remote executable remains the product acceptance target.

## Proposed change

See [Verification Specification](../../verification.md) for functional blocks B01–B08, tests T01–T15, qualification levels, timing targets and existing measurements. It proposes using current Cargo package boundaries, moving only measured heavy dependencies out of otherwise independent application blocks, and retiring superseded experiments only after equivalent production coverage is proven.

The current 79.932 s command probe includes ten evaluations and separate guest engine setup, not one 80 s model evaluation. The cache logs show identical Windows cache keys with misses; cache inventory could not be inspected. Neither issue is resolved by this document.

## Acceptance

Review the block boundaries, expected observations, proposed scope and time targets with the maintainer. Subsequent implementation must demonstrate independent block checks, reliable cache reuse between two branches, retained isolation coverage and actual product workflow evidence. Do not change resolver policy, disable tests, add dependencies or alter execution admission in this documentation PR.

## Status

Specification only. No product build or test results claimed.
