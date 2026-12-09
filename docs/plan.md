# Integration plan

I001–I009 are accepted direct-control foundations. I010–I012a retain experimental evidence; their shared Runtime direction is withdrawn by [issue #33](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/33). Do not merge the stacked I012/I012a branches as they stand.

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
| I010 | [Python reference investigation](dhf/changes/0010-python-execution.md) | Historical evidence; Runtime selection withdrawn |
| I011 | [Shared Runtime integration](dhf/changes/0011-cbpf-runtime.md) | Merged historically; recovery required |
| I012/I012a | Editor / build experiments | Open experimental PRs; selectively review independent work |
| I013 | [Independent execution architecture](dhf/changes/0013-independent-execution.md) | Restore baseline, audit, then qualify a standalone experiment |
| I014 | [Source-only CBPF experiment](dhf/changes/0014-cbpf-source.md) | Prove qualified source loading without CAD |
| I015 | [Separate transport and verification](dhf/changes/0015-control-separation.md) | Independent protocol library and preserved fixture regression |

| I016a | [Actual native callback](dhf/changes/0016-native-callback.md) | Real CBPF command through Rust with upstream synthetic response |
| I016b | [Real native model run](dhf/changes/0016b-real-model.md) | Trusted source file to actual CAD, independent geometry and original preservation |

| I017 | [Trusted desktop editor](dhf/changes/0017-editor.md) | Run edited unsaved text through actual CAD worker and verify geometry |

| I019 | [Prepared environment experiment](dhf/changes/0019-prepared-environment.md) | Dependency-only image, real offline build and fresh-runner transfer |
| I019a | [Source CI](dhf/changes/0019a-source-ci.md) | No project wheels; targeted tasks; both native platforms |
| I019b | [Prepared ordinary Linux CI](dhf/changes/0019b-prepared-ci.md) | Exact image pin, unchanged workflow checks and actual ordinary update |

| I019c | [Independent image maintenance](dhf/changes/0019c-image-maintenance.md) | Input-triggered candidate publication, fresh-run verification, reviewed pin |

| I020 | [Lean prepared build image](dhf/changes/0020-lean-image.md) | Measured layer inventory, no graphics drivers, archive reconstruction and standard compression |

| I021 | [Desktop workbench corrections](dhf/changes/0021-workbench.md) | Windows no console, working file chooser, editor-first layout, manual acceptance |

| I022a | [Automatic SolidCraft discovery](dhf/changes/0022a-discovery.md) | Direct authenticated local discovery; advanced manual override |
| I023 | [Embedded RustPython and portable resources](dhf/changes/0023-rustpython.md) | Exact CBPF IR/callback parity, both native platforms, real desktop and relocated package without system Python |

| I018 | [Basic native primitives](dhf/changes/0018-primitives.md) | Real Box, Sphere, Cylinder; existing CBPF callbacks, exact measurement and preserved documents |

| I024 | [Independent editor tabs](dhf/changes/0024-editor-tabs.md) | Independent dirty buffers, guarded save and run origin, actual multi-tab editor CAD verification |

## Later milestones

After I019, resume I018 to qualify broader model operations and define model/session import and parameter contracts; improve the editor based on actual use. Do not defer this functionality for a broad infrastructure redesign. Integrate the editor and provide a Windows test build for trusted local source before parameters, sandbox and Assistant. Security acceptance is separate from the trusted-source pilot. Do not copy the existing Runtime or application wholesale. Start the next independent branch after merge; record DEV evidence separately.
