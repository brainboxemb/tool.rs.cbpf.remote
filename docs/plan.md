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
| I013 | [Independent execution architecture](dhf/changes/0013-independent-execution.md) | Restore baseline, audit, then test a standalone experiment |
| I014 | [Source-only CBPF experiment](dhf/changes/0014-cbpf-source.md) | Prove verified source loading without CAD |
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
| I023 | [Embedded RustPython](dhf/changes/0023-rustpython.md) | Historical separate-runtime delivery rejected; replaced by I026 |

| I018 | [Basic native primitives](dhf/changes/0018-primitives.md) | Real Box, Sphere, Cylinder; existing CBPF callbacks, exact measurement and preserved documents |

| I024 | [Independent editor tabs](dhf/changes/0024-editor-tabs.md) | Integrated in I026 |
| I025 | [Bounded model source transfer](dhf/changes/0025-worker-source-frame.md) | Integrated in I026 |
| I026 | [One executable](dhf/changes/0026-single-executable.md) | PR and permanent DEV passed; maintainer confirmed ZIP works |
| I027 | [Documentation](dhf/changes/0027-change-documents.md) | Integrate readable change documents and product architecture |

## Next milestones

The maintainer agreed the sequence on 10 December 2026 and explicitly moved diagnostics into I028. Keep the previous workbench as the visual and functional reference.

| Step | Goal | Scope |
| --- | --- | --- |
| I028 | [Workbench](dhf/changes/0028-workbench.md) | Restore menu, toolbar, editor, docking layout, status bar, themes and functional Problems, Output and Communication panels. |
| I020a | [Reuse compiled dependencies](dhf/changes/0020a-compiled-dependencies.md) | Correct repeated cold builds before I029; prove reuse across separate hosted runs on both platforms. |
| I029 | [Project Explorer](dhf/changes/0029-project-explorer.md) | Local files, directories and project descriptors. |
| I030 | [Box Boolean tests (historical)](dhf/changes/0030-box-booleans.md) | Operation-specific implementation superseded by I030r; retain regression evidence. |
| I030r | [Generic CBPF model execution](dhf/changes/0030r-generic-execution.md) | Remove application CAD-operation dispatch, retain explicit document ownership, test representative real models. I030a/I030b operation slices superseded. |
| I031 | [Parameters](dhf/changes/0031-parameters.md) | Read, edit and apply confirmed parameter values into a new CAD tab. |
| I031a | [Close editor tabs](dhf/changes/0031a-tab-close.md) | Direct close controls and explicit dirty-source decision. |
| I031b | [CI configuration alignment](dhf/changes/0031b-ci-alignment.md) | Restore SCPF/catalog conventions before Run History. |
| I032 | [Run history](dhf/changes/0032-run-history.md) | Read-only retained Run and Apply observations for the active source tab. |
| I033 | [API reference](dhf/changes/0033-api-reference.md) | Integrate the exact generated CBPF reference and read-only browser. |
| I034 | [Assistant](dhf/changes/0034-assistant.md) | Explicit local ACP chat; PR and permanent DEV tests passed. Real configured provider manual acceptance remains open. |
| I035 | [Explicit model context](dhf/changes/0035-assistant-model-context.md) | Exact unsaved source and selected API entries; PR and permanent DEV tests passed. |
| I036 | [Source proposal selection](dhf/changes/0036-assistant-source-proposals.md) | Local review of a complete replacement from an eligible finished response; PR and permanent DEV tests passed. |
| I037 | [Compare and accept source](dhf/changes/0037-apply-assistant-proposal.md) | Guarded local unsaved replacement and editor Undo/Redo; PR and permanent DEV tests passed. |
| I038 | [Reviewed source to SolidCraft](dhf/changes/0038-reviewed-model-run.md) | PR and permanent DEV passed; fixed reviewed source through ordinary Run and independent geometry checks. |
| I039 | [Explicit retained Run context](dhf/changes/0039-run-result-context.md) | PR and permanent DEV passed; selected completed Run/Apply observation, explicit preview and no automatic sharing. |
| I040 | [Hosted Linux setup](dhf/changes/0040-linux-gui-setup.md) | Existing bounded package-index recovery reused; PR and permanent DEV passed. |
| I041 | [Successful Run feedback](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/131) | Verify actual CAD observation through the selected result-only peer context. |
| I042 | [Retained result request bound](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/133) | Preserve the previous preview on serialized request overflow. |
| I043 | [Mandatory sandbox and document interface](dhf/changes/0043-sandbox-document-interface.md) | Record approved target and scope; no new execution authority. |
| I044 | [Shared document revisions](dhf/changes/0044-document-revisions.md) | Extract the existing document owner; invalidate stale source captures even after text is restored. |
| I045 | [Source provenance and execution admission](dhf/changes/0045-source-execution-admission.md) | Integrate restrictive origin tracking separately; I045b #173 remains the mandatory shared execution boundary. |

| I047 | [Independent measurement reuse](dhf/changes/0047-independent-measurement-reuse.md) | Keep geometry verification coverage; PR and permanent DEV passed. |
| I048 | [Compact Assistant](dhf/changes/0048-assistant-layout.md) | Keep explicit Connect visible; combine with I049 workbench acceptance. |
| I049 | [Workbench layout and editing actions](dhf/changes/0049-editor-actions.md) | Restore standard editing and visual hierarchy; actual native-platform render evidence. |

### Independent product and isolation tracks (maintainer decision, 11 December 2026)

The maintainer directed a split at 17:41 UTC: finish and release the ordinary trusted-local Remote with the existing embedded RustPython, while developing the isolated WASM execution independently. See [Verification Specification](verification.md) and [I071](dhf/changes/0071-verification-specification.md). Track A must build and pass its tests without Wasmtime or the guest. Track B keeps the I043 isolation requirements and its own engine tests; integrate the isolated variant only after acceptance. Use shared workbench, document, CAD operation and transport code in one workspace. No untrusted/agent-originated native execution, no autonomous Assistant in the ordinary release. The eventual shared isolated path is not a gate for Track A. Both variants may continue to release independently, using separate build jobs, test reports and artifacts (maintainer clarification 17:43 UTC). No combined build or release gate. The precise build variant and CI changes remain to be implemented and verified.

### Ordinary workflow recovery priority (11 December 2026)

Maintainer acceptance reported connection discovery, catalog project Run and parameter-read failures, and insufficient Communication diagnostics. [Issue #195](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/195) blocks release acceptance. Restore the normal workbench before further Assistant expansion.

| Step | Goal | Scope |
| --- | --- | --- |
| I066 | [Shared workbench commands](dhf/changes/0066-workbench-commands.md) | Common owner-side command names, submission IDs, GUI and executable smoke dispatch; no listener yet. |
| Follow-up | Local MCP and ordinary workflow | Restore the previous authenticated local MCP server as a thin adapter; test actual catalog source/project, parameters, Apply and Communication. Keep test authorization separate from autonomous Assistant grants. |

### Project workflow corrections (12 December 2026)

| Step | Goal | Scope |
| --- | --- | --- |
| I100 | [Project pane and Activity Bar](dhf/changes/0100-project-pane.md) | Separate Explorer and Project settings; opening a descriptor must not display an editing dialog. |
| I101 | [Project association on source open](dhf/changes/0101-project-association.md) | Open descriptors and Python files consistently, select the exact target and preserve source tabs. |
| I103 | [Single and named targets in one form](dhf/changes/0103-target-form.md) | Display Default without schema conversion; convert only for an explicitly added target. |
| I102 | [Explicit project switch decisions](dhf/changes/0102-project-switch.md) | Save, Discard or Cancel; keep unsaved settings on failure and preserve source tabs. |
| Follow-up | [Independent GUI verification ownership](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/274) | Remove GUI startup dependency from the secure engine before narrowing the CI impact. |

Project Run with imports and named targets remains an execution issue (#195, #217); opening and navigating projects does not grant execution authority. The original catalog Bracket desktop hole failure (#253) is resolved by S154, with I110 permanent CAD-014 coverage on Linux and Windows. Exact world-ray parity remains separate. I112 updates the accepted CBPF dependency and adds CAD-015/CAD-016 coverage for cardinal and named-profile Draft; integration requires the exact passing Remote candidate.

### Assistant restoration priority (11 December 2026)

Restore the previous Remote's existing authoring workflow rather than introduce a new skills system. Keep two selectable modes: Authoring (proposed default; user initiates isolated Run) and Authoring & Execution (agent may also Run and inspect the exact result). Expose validation as a separate follow-up to authoring; source/model validity is not proof of geometry. The mode must control actual tool capabilities. Reuse the previous role, tool schemas, version-matched catalog and regression cases; adapt their implementation to the current document owner and WASM path. No old Runtime dependency. External provider containment is required in both modes. Keep Assistant launch disabled until the applicable boundary tests pass.

| Step | Goal | Scope |
| --- | --- | --- |
| I060 | [Restore API index and lookup](dhf/changes/0060-assistant-reference.md) | Reuse the current catalog and old reference lookup behavior; test-only adapter, no new agent grant. |
| I045 / I054 | Source admission and isolated CAD Run | Existing prerequisites for safe user-initiated Run of agent-authored source. |
| I061 | [Restore scoped model authoring tools](dhf/changes/0061-model-authoring.md) | Reuse existing model tools and current document owner; no autonomous Run. |
| I062 | [Generic WASM command transport](dhf/changes/0062-generic-wasm-transport.md) | Reuse the existing host dispatch, without a model-specific sequence; ordinary user Run prerequisite. |
| I063 | [Restore model validation](dhf/changes/0063-model-validation.md) | Use I052 and exact source revisions. |
| I064 | [Restore negotiated authoring grant](dhf/changes/0064-authoring-grant.md) | Reuse the former API-first role and explicit HTTP MCP grant; no production launch. |
| I058 | [Actual multi-command WASM CAD verification](dhf/changes/0058-multi-command-wasm-cad.md) | Use generic I062 transport; inspect parameter, sketch and multi-body results with actual SolidCraft. |
| I065 | [Assistant owner bridge](dhf/changes/0065-assistant-owner-bridge.md) | Restore bounded session-specific owner queue and editor undo. |
| Later | Selectable autonomous execution | Reuse retained inspection; I058/I059 and external containment remain applicable. |

### Sandbox migration priority (Track B, independent of ordinary release)

The following are proposed implementation milestones, not assigned changes or evidence. Finish independent I042 maintenance without expanding native execution authority. Prioritize sandbox work over additional autonomous Assistant features in Track B; do not block the ordinary Track A release on these milestones.

- Extract the existing revision-bound document owner (I044). Enforce provenance and fail-closed native admission before enabling any new agent operation; independently verify session grants.
- Independently test embedded WASM evaluation with RustPython and actual CBPF, bounded resources and no ambient I/O. Measure normal incremental build and runtime cost.
- Test the trusted host CAD document capability and isolated Run/inspection with real SolidCraft on both platforms. Keep existing native path limited to trusted local source until equivalent WASM acceptance.
- Test agent process/tool containment, revocation and repeated edit/validate/run/inspect without per-action approvals. Consider retirement of native evaluation only as a separate future product decision; equivalent isolated acceptance does not automatically end the ordinary release track.

Measure startup, incremental GUI and execution rebuilds, CI feedback and representative model run times as development proceeds. Do not introduce a new build architecture without measured need. Every acceptance ZIP contains one standalone executable and an automatically generated report with individual test cases. Keep manual acceptance and public redistribution rights separate.

