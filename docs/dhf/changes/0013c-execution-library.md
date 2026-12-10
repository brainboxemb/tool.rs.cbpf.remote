# I013c — Implement the standalone execution library (#33)

## 1. Purpose

Implement the I013b fixture contract as an independently testable workspace library.

## 2. Change and requirements

Add a local model-execution crate with only the already-used serde_json external dependency. Keep the application as the default workspace member and do not link the evaluator into the historical app baseline yet.

Generate the workspace lock with Cargo. A temporary bootstrap workflow is allowed only for obtaining and verifying that lock; remove it before integration.

Use one independent execution task in the existing CI resolver. It runs package-specific Cargo tests and verifies the dependency graph without building or uploading the GUI application.

## 3. Acceptance criteria

- The I013b behavior tests pass, and the standalone dependency graph contains only the local crate and required JSON libraries.
- The generated lock adds the local crate without unrelated version changes.
- Both platforms pass workspace integration and the existing direct CAD regression.
- Selection tests verify independent execution, mixed scope and evidence-only upload, including a failed application prerequisite.
- An evaluator-only edit demonstrates that no application build is needed.

## 4. Status and verification history

Historical library implementation. See [I013b](0013b-execution-experiment.md) and the [DHF report index](../reports/README.md). No product interpreter or distribution approval follows from the fixture results.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0013c-execution-library.md).
