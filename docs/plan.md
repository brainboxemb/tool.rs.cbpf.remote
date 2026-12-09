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
| I012 | Model editor | Open and edit model files |
| I013 | Parameters | Edit and apply parameters |
| I014 | Sandbox | Enforce agreed file and execution permissions |
| I015 | Assistant | Integrate the agreed agent workflow |

I001–I009 are completed integration steps. I010 records the Python reference experiment and shared Runtime integration direction; I011–I015 are planned scopes, not completed features. Define the individual change and acceptance criteria before implementation. Later steps may be split after investigation. Start the next branch after merge; do not wait idle for DEV CI. Record the DEV result separately. Do not copy the existing application or runtime wholesale.
