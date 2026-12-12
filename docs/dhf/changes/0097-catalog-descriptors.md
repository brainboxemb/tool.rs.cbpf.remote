# I097 — Verify all catalog project descriptors (#261)

## Goal

Check the actual project configurations now present in the CAD catalog against the existing Remote project reader, not a second project format.

## Inputs

Pin catalog revision `29b0c24dc9df69b8c6af7ec986594387285cd944`. Store all 33 `proj.yml` sources with their original Git blob identity, the corresponding published `ci.yml` source/variant order and the actual paths observed in the catalog tree. Store the data-only fixture under `src/project/fixtures/`, next to its only consumer, the project parser tests. This uses the existing Standard application test scope rather than triggering the unrelated secure-engine checks from general verification files. Use placeholder entry files and import directories when testing descriptor loading; these are configuration tests, not CAD execution or source admission evidence.

## Checks

- Parse every exact descriptor with `Settings::parse`, load through `Project::load` and resolve each target in published order, on Linux and Windows. Round-trip parsed settings without changing the catalog sources. Verify distinct entry paths, schema and target count.
- Check the catalog tree contains every published target and referenced import directory at the pinned revision. For relative imports, normalize the path against the project directory and require that it stays inside the catalog root. Preserve the ordering and relative paths. No automatic expansion of the user-selected workspace. Projects importing sibling components require opening the catalog root in Explorer before opening the project; explain this in the user guide.
- Keep project Run and Apply behavior unchanged. The open I073/I082/I084 candidates must independently verify actual CAD execution; the I045c origin decision and Bracket failure are not closed by this change.

## Acceptance

All published descriptors and target paths pass the data-only tests on both platforms. Record exact counts, source revision and results. Do not equate configuration coverage with model execution coverage.
