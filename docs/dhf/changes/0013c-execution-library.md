# I013c — Standalone execution fixture library (#33)

Implement the [I013b experiment contract](0013b-execution-experiment.md) as a local workspace crate, not an application feature. Keep the existing app as the default member and do not link the evaluator into it. Only serde_json, already locked by the app, is needed for structured result validation. No Forge Runtime or guest.

The session has no local Cargo. First draft stage: a temporary, branch-bound hosted workflow runs standard cargo update --workspace to obtain the generated lock, prints its exact delta and SHA-256, builds/tests only the new package on Linux and measures cold, warm and source-edit build. Do not treat this bootstrap as product CI. Restore the original workflow and exact generated lock before integration. No permanent framework or package build is added for lock generation. Record the dependency tree and verify no unrelated locked identities changed.

Before merge, define and verify how the normal CI can test the independent package without compiling GUI for package-only edits. Run ordinary app regression once for workspace integration, and the isolated package tests. No product integration, security acceptance or Windows distribution claim. All scripts used for verification are fixed trusted fixtures without subprocess descendants.
