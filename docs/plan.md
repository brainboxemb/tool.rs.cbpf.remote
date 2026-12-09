# Integration plan

| Step | Goal | Acceptance |
| --- | --- | --- |
| I001 | [Hello World](dhf/changes/0001-hello-world.md) | Linux and Windows binary, test and timing baseline |
| I002 | [Minimal GUI](dhf/changes/0002-gui-window.md) | Open and close a window; measure build cost |
| I003 | [Direct SolidCraft connection](dhf/changes/0003-direct-control.md) | Read desktop state without changing a model |
| I004 | [First CAD model](dhf/changes/0004-first-box.md) | Create and measure one box; preserve original document |
| I005 | [Build and CI design](dhf/changes/0005-build-architecture.md) | Review the architecture and implementation acceptance cases |
| I006 | [Implement the build and CI design](dhf/changes/0006-build-ci.md) | Verify local and hosted task selection, independent DEV runs and documentation-only handling |
| I007 | [SolidCraft connection from GUI](dhf/changes/0007-gui-connection.md) | GUI configures and triggers connection; independent worker owns transport; show state without blocking UI |
| I008 | [Align build, CI and verification modules](dhf/changes/0008-module-layout.md) | Separate tooling packages; Linux-first CI; stub-first development; explicit desktop/platform checks |
| I009 | [CAD commands from GUI](dhf/changes/0009-gui-cad-command.md) | Create a test model; show failed command, document ID and safe SolidCraft error ([#15](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/15)) |
| I010 | [Python execution investigation](dhf/changes/0010-python-execution.md) | Measure feasibility and cost of executing a small Python model |
| I011 | [CBPF integration](dhf/changes/0011-cbpf-runtime.md) | First prove the pinned Runtime with a stub; then generate and independently verify a CBPF model in SolidCraft |
| I012 | [Model editor and first manual test](dhf/changes/0012-model-editor.md) | Open and edit a simple CBPF model, run it against SolidCraft, display result/errors; provide a Windows test build with the matching guest and instructions |
| I012a | [Efficient application builds and clear reports](dhf/changes/0012a-build-correction.md) | One selected build, independent crates, cache reuse, measured development feedback; preserve manual checkpoint |
| I013 | Parameters | Edit and apply parameters |
| I014 | Sandbox | Enforce agreed file and execution permissions |
| I015 | Assistant | Integrate the agreed agent workflow |

I001–I011 are complete. I012 automated acceptance passed; manual test and integration are pending. I012a corrects build and reporting before I013. Later steps are planned scopes, not completed features. Define the individual change and acceptance criteria before implementation. Later steps may be split after investigation. Start the next branch after merge; do not wait idle for DEV CI. Record the DEV result separately. Do not copy the existing application or runtime wholesale.

## First maintainer test

At I012, provide a downloadable Windows test build (not a production release) with the matching verified Runtime guest, a simple editable CBPF example, connection and Run controls, visible errors, and short installation/run instructions. Verify the actual model and preserved existing documents. Stop at this checkpoint for the maintainer's manual test before adding parameters or Assistant features. The initial test is for trusted local model source only; do not imply that the later file-permission and sandbox acceptance is complete.
