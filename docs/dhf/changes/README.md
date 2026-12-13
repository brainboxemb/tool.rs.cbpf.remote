# Change documents

A change document is a reviewable description of an engineering change. It is not a work diary, a build log or a formal test report.

## Document structure

1. **Purpose:** Explain the problem and why the change is needed.
2. **Change and requirements:** State what must change. Identify proposed implementation choices and alternatives separately from agreed requirements.
3. **Acceptance criteria:** Define observable expected results before implementation.
4. **Status and verification history:** State whether a decision is proposed, approved, rejected, superseded or implemented. Link to the supporting verification evidence.

Use complete English sentences, short paragraphs, and lists or tables where they make a contract easier to review. Keep CI run IDs, commit hashes, benchmark details, lockfile changes and failed attempts in the verification records or a linked historical appendix. A passed test does not establish that the maintainer approved the architecture.

Keep each change focused. Use the next available ID for new work. Do not silently rewrite past test results or turn a temporary experiment into a product requirement.

## Current decision requiring correction

The maintainer rejected the separate worker executable and runtime directory described in I023 on 9 December 2026. The Windows product must be one self-contained `cbpf-remote.exe`. [I026](0026-single-executable.md) replaces the rejected package. Its automated Linux and Windows qualification passed; the maintainer confirmed the Windows ZIP works.

## Change index

| Change | Document |
| --- | --- |
| I001 | [First Rust application](0001-hello-world.md) |
| I002 | [First desktop window](0002-gui-window.md) |
| I002a | [Simplify CI](0002a-ci-cleanup.md) |
| I002b | [CI module layout](0002b-module-ci.md) |
| I003 | [Direct SolidCraft connection](0003-direct-control.md) |
| I004 | [First CAD model](0004-first-box.md) |
| I005 | [Build and CI design](0005-build-architecture.md) |
| I006 | [Build and CI implementation](0006-build-ci.md) |
| I007 | [GUI connection](0007-gui-connection.md) |
| I008 | [Separate tooling modules](0008-module-layout.md) |
| I009 | [GUI test box](0009-gui-cad-command.md) |
| I010 | [Python investigation](0010-python-execution.md) |
| I011 | [Shared Runtime experiment (withdrawn)](0011-cbpf-runtime.md) |
| I013 | [Remove inherited Runtime](0013-independent-execution.md) |
| I013b | [Independent execution experiment](0013b-execution-experiment.md) |
| I013c | [Standalone execution library](0013c-execution-library.md) |
| I014 | [Load actual CBPF source](0014-cbpf-source.md) |
| I015 | [Transport separation](0015-control-separation.md) |
| I016a | [Native callback](0016-native-callback.md) |
| I016b | [Real CBPF model](0016b-real-model.md) |
| I017 | [Editor model execution](0017-editor.md) |
| I018 | [Native primitives](0018-primitives.md) |
| I019 | [Prepared environment](0019-prepared-environment.md) |
| I019a | [Source tooling](0019a-source-ci.md) |
| I019b | [Prepared Linux CI](0019b-prepared-ci.md) |
| I019c | [Image maintenance](0019c-image-maintenance.md) |
| I020 | [Lean image](0020-lean-image.md) |
| I021 | [Workbench repair](0021-workbench.md) |
| I022a | [Automatic discovery](0022a-discovery.md) |
| I023 | [Embedded RustPython (delivery design rejected)](0023-rustpython.md) |
| I024 | [Independent editor tabs](0024-editor-tabs.md) |
| I025 | [Bounded model source transfer](0025-worker-source-frame.md) |
| I026 | [One executable](0026-single-executable.md) |
| I027 | [Change document rewrite](0027-change-documents.md) |

| I028 | [Workbench and diagnostics](0028-workbench.md) |
| I028a | [Source editor line numbers](0028a-editor-line-numbers.md) |

| I020a | [Reuse compiled dependencies](0020a-compiled-dependencies.md) |
| I029 | [Local Project Explorer](0029-project-explorer.md) |

| I030 | [Model execution: primitive box Boolean operations (superseded)](0030-box-booleans.md) |
| I030r | [Generic CBPF model execution](0030r-generic-execution.md) |
| I030s | [Document-owned configuration, sheet and material commands](0030s-document-local-scope.md) |
| I031 | [Parameter workbench](0031-parameters.md) |

| I031a | [Direct editor tab close](0031a-tab-close.md) |

| I031b | [CI configuration alignment](0031b-ci-alignment.md) |

| I032 | [Read-only source run history](0032-run-history.md) |

| I032a | [Direct control failure evidence](0032a-control-evidence.md) |

| I033 | [Version-matched API reference](0033-api-reference.md) |

| I034 | [Optional local Assistant](0034-assistant.md) |

| I035 | [Explicit Assistant model context](0035-assistant-model-context.md) |

| I036 | [Assistant source proposal review](0036-assistant-source-proposals.md) |

| I037 | [Compare and accept Assistant proposal](0037-apply-assistant-proposal.md) |

| I038 | [Reviewed source to SolidCraft](0038-reviewed-model-run.md) |

| I039 | [Explicit retained Run context](0039-run-result-context.md) |

| I040 | [Shared hosted Linux package setup](0040-linux-gui-setup.md) |

| I042 | [Retained result request bound](0042-result-request-bound.md) |

| I043 | [Mandatory sandbox and document interface](0043-sandbox-document-interface.md) |

| I044 | [Shared document revisions](0044-document-revisions.md) |

| I045 | [Source provenance and execution admission](0045-source-execution-admission.md) |

| I045d | [Validate with the execution guest](0045d-execution-guest-validation.md) |
| I045e | [Preserve bounded model output](0045e-guest-output.md) |
| I045f | [Embed the execution guest](0045f-embed-execution-guest.md) |

| I047 | [Independent measurement reuse](0047-independent-measurement-reuse.md) |
| I048 | [Compact Assistant setup](0048-assistant-layout.md) |
| I049 | [Workbench layout and editing actions](0049-editor-actions.md) |
| I050 | [Toolbar presentation](0050-toolbar-presentation.md) |

| I051 | [ForgeScript Assistant context](0051-assistant-model-context.md) |

| I052 | [Import-free CBPF WASM validation](0052-wasm-validation.md) |

| I052a | [Dependency image test target](0052a-image-test-target.md) |

| I053 | [CBPF backend commands from WASM](0053-wasm-backend-command.md) |

| I054 | [Actual SolidCraft geometry from WASM](0054-wasm-real-cad.md) |

| I054a | [Restore dependency-image CAD test target](0054a-image-cad-target.md) |

| I055 | [SolidCraft backend scope verification](0055-solidcraft-scope.md) |

| I056 | [Uncertain control delivery](0056-uncertain-control-delivery.md) |

| I057 | [Host-owned document scope in control transport](0057-scoped-control-request.md) |

| I060 | [Restore Assistant API reference tools](0060-assistant-reference.md) |

| I061 | [Restore scoped model authoring tools](0061-model-authoring.md) |
| I062 | [Generic bounded WASM command transport](0062-generic-wasm-transport.md) |

| I063 | [Restore revision-bound model validation](0063-model-validation.md) |

| I064 | [Restore negotiated authoring grant](0064-authoring-grant.md) |

| I058 | [Actual multi-command WASM CAD verification](0058-multi-command-wasm-cad.md) |

| I059 | [Correlated cancellation](0059-request-cancellation.md) |

| I059b | [Interrupt cancelled WASM evaluation](0059b-wasm-cancellation.md) |

| I065 | [Assistant owner bridge](0065-assistant-owner-bridge.md) |

| I066 | [Shared workbench commands](0066-workbench-commands.md) |

| I071 | [Functional block verification](0071-verification-specification.md) |

| I072 | [Separate ordinary product and WASM engine builds](0072-separate-builds.md) |

| I067 | [SolidCraft discovery diagnostics](0067-discovery-diagnostics.md) |

| I068 | [Communication command names and actions](0068-communication-command-names.md) |

| I070 | [Catalog Bolted Flange Run and parameter read](0070-catalog-bolted-flange.md) |

| I069 | [Local Remote MCP adapter](0069-local-mcp.md) |

| I074 | [Verify SolidCraft 0.61 desktop](0074-solidcraft-061.md) |

| I075 | [Remote MCP live desktop verification](0075-mcp-live-desktop.md) |

| I076 | [Parameter read mismatch diagnostics](0076-parameter-read-diagnostic.md) |

| I077 | [Update CBPF to S139](0077-cbpf-s139.md) |

| I078 | [Run again after repeated Apply](0078-run-again.md) |

| I079 | [Read Run and Apply observations through MCP](0079-mcp-run-observation.md) |

| I080 | [Named project targets](0080-project-targets.md) |

| I081 | [Open Recent](0081-open-recent.md) |

| I083 | [Catalog project example](0083-catalog-target-example.md) |

| I085 | [Refresh prepared standard build image](0085-prepared-image.md) |

| I086 | [Reuse compiled module in live CAD checks](0086-compiled-module-reuse.md) |

| I087 | [Explicit model callback scope](0087-model-callback-scope.md) |

| I088 | [Isolated model filename](0088-isolated-model-filename.md) |

| I092 | [MIT license and Standard release checkpoint](0092-license-release-checkpoint.md) |

| I093 | [Standard third-party license evidence](0093-license-evidence.md) |

| I094 | [Window version placement](0094-window-version.md) |
| I096 | [Model input before CAD pre-read](0096-input-preflight.md) |

| I097 | [Catalog project descriptor checks](0097-catalog-descriptors.md) |
| I099 | [Independent stable and release CI scopes](0099-independent-ci.md) |

| I100 | [Project pane and Activity Bar](0100-project-pane.md) |

| I101 | [Project association on source open](0101-project-association.md) |

| I103 | [Single and named targets in one form](0103-target-form.md) |

| I102 | [Explicit project switch decisions](0102-project-switch.md) |

| I104 | [Independent GUI verification ownership](0104-gui-ci-ownership.md) |

| I105 | [YAML editor and project activation](0105-yaml-editor.md) |

| I106 | [Project association on editor tab selection](0106-tab-association.md) |

| I107 | [Project report evidence](0107-project-report-evidence.md) |

| I108 | [Update embedded CBPF to S154](0108-cbpf-s153.md) |

| I109 | [Product changelog](0109-product-changelog.md) |

| I110 | [Permanent Bracket desktop regression](0110-bracket-regression.md) |

| I111 | [Changelog-only CI selection](0111-changelog-ci.md) |

| I112 | [Update embedded CBPF to S156](0112-cbpf-s155.md) |

| I113 | [Desktop reference timing](0113-reference-timing.md) |

| I114 | [Collect package-local font notices](0114-font-notices.md) |

## Evidence

See the [work and verification report index](../reports/README.md). These historical reports are not necessarily formal executable-specific test reports. The rewritten historical change documents link to their original immutable versions, so the complete earlier text and evidence remain available.
