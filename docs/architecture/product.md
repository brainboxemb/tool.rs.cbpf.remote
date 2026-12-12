# CBPF Remote — product purpose and architecture baseline

**Status:** Product architecture baseline after I029 integration. I026 established the qualified single-executable delivery, I028 restored the workbench and diagnostics, and I029 restored local Explorer and project settings. I030r removes the rejected primitive-specific dispatch and experimental callback limits. The same execution path passes representative parameter, sketch, component and multi-body models, including FlexBenchDog. Automated PR checks passed on Linux and Windows; physical Windows dialog interaction remains manual acceptance. See the [user guide](../user-guide.md) and [development plan](../plan.md).

## 1. Purpose

CBPF Remote is a desktop workbench for creating, editing, running and inspecting CBPF Python CAD models with SolidCraft.

The user works in Remote to develop the model source. CBPF defines modeling semantics and translates CAD operations. SolidCraft creates, displays and manages CAD geometry. Remote provides the editing experience, connects the source to the CAD session, and presents the results.

The new application is a clean engineering rebuild of that workbench. It is not a new GUI concept, a Python runtime product, a CAD engine or a collection of demonstration commands. The previous application provides the functional and user-interface reference. Rebuild implementation boundaries where necessary, without unnecessarily redesigning the established user experience.

## 2. Product requirements

- Deliver one self-contained Windows executable, `cbpf-remote.exe`, containing RustPython, CBPF and the required standard library. The installed SolidCraft desktop is external to Remote.
- Do not require a separate worker executable, runtime directory, system Python, CBPF checkout or Forge Runtime. I043 permits an embedded Wasmtime engine for the mandatory sandbox target.
- Preserve the established editor workflow. Opening a source file does not run it; editing a source does not silently overwrite it; running a model uses the selected source.
- Use the public CBPF modeling interface. Do not duplicate its geometry translation or add an application-specific modeling language.
- Keep the interface responsive and associate diagnostics and CAD results with the exact source that produced them.
- Use direct local SolidCraft discovery and communication. Keep the token out of the interface and diagnostics.
- Define and verify the supported execution and failure behavior before presenting a build to the maintainer.
- Attach an executable-specific test report to the delivered binary. A development log or green CI summary is not a substitute.

These requirements do not imply that every feature of the previous preview was qualified or must be implemented in the first acceptance build.

## 3. Existing workbench: the reference, not a new design

Use the previous Remote's [user manual](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/docs/user_manual.md), [software design](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/docs/design.md) and [workbench implementation](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/src/workbench_ui.rs) at the pinned revision. Review the existing visual layout and behavior before changing GUI source. Reuse suitable UI and state-management code after checking its dependencies. Do not copy obsolete execution adapters or controller infrastructure.

| Workbench area | Established behavior to retain | New repository baseline |
| --- | --- | --- |
| Menu, toolbar and editor | File actions, source editing, Run, theme and status | I028 integrates the menus, toolbar, source editor, status bar, two themes and diagnostics. Full visual parity remains manual acceptance. |
| Documents | Multiple tabs, dirty state, guarded open/save/close | Independent editor tabs are integrated through I026; I031a adds direct per-tab close with explicit dirty-source decisions. |
| Explorer and projects | Browse local model files and open project descriptors | I029 integrates a bounded local inventory, independent editor open actions and typed project settings. Configured project imports are not executed. |
| Model execution | Execute selected source, preserve existing CAD work, show result | Generic document-scoped CBPF callbacks; representative model execution (including FlexBenchDog) verified through the single executable on Linux and Windows. |
| Problems and output | Source-linked diagnostics, execution output and communication | I028 integrates recorded action failures, run output and observed CAD communication. No automatic syntax validation or invented progress. |
| Runs and parameters | Run history, confirmed values and pending edits | I031 restores the confirmed parameter table and guarded Apply to a new CAD tab. I032 adds read-only session Run/Apply history. |
| API reference | Search the matching CBPF modeling API | I033 restores the read-only version-matched catalog and browser. |
| Assistant | Optional docked or separate window, explicit model access | I034 restores opt-in local ACP chat; I035 adds explicit, previewed source and API context; I036 adds read-only source proposal review; I037 adds a separate guarded local approval into the unsaved editor. CAD execution remains explicit. |

This table records integrated scope, not a completed manual visual inspection. The previous interface is the reference; the target feature scope and acceptance order need review. No new layout or toolkit is proposed here.

## 4. Proposed software responsibilities

```text
CBPF Remote (one application executable)
    |
    +-- Workbench presentation
    |      menus, editor, explorer, diagnostics, parameters, runs
    |
    +-- Application state and commands
    |      documents, source revisions, actions, run results
    |
    +-- Model execution
    |      embedded RustPython and actual CBPF library
    |
    +-- CAD session and control
           native command forwarding, target document, connection
                         |
                         v
                   SolidCraft desktop
```

| Responsibility | Boundary |
| --- | --- |
| Presentation | Renders state and sends user actions. No interpreter or socket ownership. |
| Documents and application state | Own source identity, revisions, dirty state, selection and result association. Independently testable without a window. |
| Model execution | Loads and executes actual CBPF source through RustPython. Does not own the SolidCraft socket or reproduce CBPF geometry. |
| CAD session | Owns the connection and target document lifecycle. Restricts host-owned document/global/external I/O actions; forwards model arguments and results unchanged. |
| Control protocol | Performs authenticated, bounded request/reply communication. Does not interpret geometry or presentation. |

These are logical responsibilities, not separate processes, distributable programs or a requirement to create a crate for every row. I026 links RustPython and frozen Python libraries into the application. Each model run uses an internal mode of the same executable. The application owns the CAD connection and supervises the child process with bounded input, output and a timeout. No companion runtime is distributed. This is not a security sandbox.

## 4a. Approved target: sandbox and document interface (I043)

The 2026-12-10 maintainer decision supersedes the earlier prohibition on Wasmtime. The existing native evaluator is transitional and does not provide isolation. The target uses one shared WASM model execution path for human and agent, with RustPython and actual CBPF inside the guest. No agent-originated source may fall back to native, even if a human accepts it. This is a target, not a claim about the current executable.

```text
Workbench (human)        Contained agent (scoped session)
          \                    /
           Document interface (trusted Remote)
            | source revisions, working copies, results
            | session authorization and publication
            v
       WASM execution (RustPython + CBPF)
            | bounded document-local CAD requests
            v
       Trusted CAD session -> isolated SolidCraft working document
```

I044 moves the existing source-state owner into an application document module. Source captures include monotonic revisions: restoring earlier text does not reactivate an old approval or current-result association. This is a prerequisite only; it does not establish sandboxing or source provenance.

The document interface exposes source, revision-bound edits, validation, Run, diagnostics, measurement and result inspection. An agent grant applies to one working document and bounded session, not a filesystem or terminal. The agent may iterate without prompting on every operation; the user retains revocation and explicit publication. The host independently restricts CAD requests to its working document; generic transport does not grant authorization. CBPF owns modeling semantics. No ambient guest filesystem/network/process access; approved project imports are immutable source snapshots. External ACP agents require separate containment of their process and tools before autonomous operation. See [I043](../dhf/changes/0043-sandbox-document-interface.md) for the interface proposal and verification gates.

## 5. Main user flow

```text
Open model or project
        |
        v
Edit selected source ----> Save when requested
        |
        v
Explicit Run
        |
        v
Capture exact source revision
        |
        v
RustPython evaluates CBPF
        |
        v
Forward CAD commands to SolidCraft
        |
        v
Report success or failure for that source revision
```

I031 parameter observation is bound to the exact generated document and captured source revision. Apply checks the original document revision and rows, executes the captured source into a distinct new CAD document through the same worker, applies the confirmed and pending literal inputs as one targeted batch and independently reads back the result. The original source and earlier CAD documents are not written. A stale binding is refused before creation; failure after creation may leave a partial tab. See [I031](../dhf/changes/0031-parameters.md) for the detailed behavior.

I032 retains the latest 16 accepted Run and Apply actions in the GUI session. The source and result are immutable shared values; the existing Client action ID and completion Event bind observations to the run. The Runs panel filters by active source-tab ID and compares captured path/text with the editor. It reads recorded measurements, parameter observations, diagnostics and the shared bounded trace, never live CAD. Selection does not change the editable parameter binding. A failed operation has no confirmed measurement; an unsuccessful parameter read does not invalidate already measured geometry. Restart clears history; closing a source tab removes access to its records. See [I032](../dhf/changes/0032-run-history.md).

I033 uses the existing generated API artifact for the exact embedded CBPF revision. The build verifies source and artifact identity before compiling. The single executable embeds the unchanged artifact and lazily loads one read-only catalog shared by the browser and I035 explicit Assistant selection. A bare Cargo build without the verified source marker does not offer unverified API entries. Browsing and copying examples never grant execution or mutate the model. See [I033](../dhf/changes/0033-api-reference.md).

I034 restores the optional chat workflow with an independent bounded ACP connection worker, explicit local adapter selection and read-only immutable UI snapshots. It uses no CAD client or editor handle, no MCP endpoint and no new application runtime. Ordinary process descendants are supervised using Linux process groups or Windows Job Objects. The original external agent retained its OS permissions; that transport is not a sandbox. I051 suspends production Assistant launch and proposal application until real containment is qualified. The legacy transport remains test-only; the restricted executable is not an accepted agent-authoring product. Real provider compatibility and isolated execution are open. See [I034](../dhf/changes/0034-assistant.md).

I035 captures the selected editor's exact unsaved text and explicitly selected documentation from the same verified catalog. The UI previews the actual composed text and serialized request size; the worker rejects oversized requests before changing the session. Ordinary chat sends no implicit model context. Tab identity and path comparison remain local; no new file, terminal, MCP or CAD authority. The external agent retains its ordinary OS permissions. See [I035](../dhf/changes/0035-assistant-model-context.md).

I036 retains a local source capture for the exact accepted prompt ID, bounded by the existing turn retention. Only a complete Python block from a normally completed, non-cancelled source-bound response can be selected for review. The original source and replacement remain read-only; a stale source mismatch is explicit. No editor mutation, save, MCP or CAD operation is granted. See [I036](../dhf/changes/0036-assistant-source-proposals.md).

I037 adds an explicit one-shot approval of the reviewed complete replacement. View checks the existing workbench edit guard and exact captured source before replacing the active buffer using the editor's existing Undo/Redo state. No save, parameter Apply, CAD Run, new agent execution authority or new runtime follows acceptance. The conservative changed range is not a minimal diff. See [I037](../dhf/changes/0037-apply-assistant-proposal.md).

File operations, validation, execution, CAD publication, parameter editing and Assistant access have different effects. Their contracts must be described separately. In particular, syntax validation is not model execution, and a timed-out CAD write may already have taken effect.

## 6. Performance and verification

Performance is a product quality requirement, not the reason the product exists. Measure user-visible behavior and development feedback separately.

| Measurement | What to measure |
| --- | --- |
| Application startup | Time until the workbench is usable. |
| Editing and interaction | Responsiveness during editing, file operations and execution. |
| Model run | Source preparation, interpreter initialization, CBPF evaluation, CAD requests and total Run time. |
| Development feedback | Actual incremental GUI edit/build/link/test; actual model-service edit/build/test. |
| CI feedback | Runner preparation, dependency transfer, build, tests, evidence upload and total time. |

Retain the previously stated prepared-environment build/test objective of less than ten seconds as a tooling goal, not a claim about total hosted CI or the single-executable build. Agree representative models and product latency targets before optimizing. Use the same workload and configuration when comparing results.

Keep independent state, protocol and execution tests fast. Use the actual SolidCraft desktop for geometry checks. Full delivery qualification must exercise the exact executable on Windows and record individual test outcomes and limitations. Manual GUI acceptance remains distinct from automatic smoke tests.

## 7. Development sequence

I026 established the working single-executable baseline. Preserve that implementation and its qualification. I027 completes the documentation baseline. I028 restores the existing workbench layout, including functional Problems, Output and Communication panels. I029 restores local Explorer and project settings without granting import execution. I030r corrects the rejected operation-specific dispatch in I030. Do not introduce a Remote CAD operation or parameter validation table. Keep host-owned document and external-resource scope separate; the current model-family boundary is not a security sandbox. The central [development plan](../plan.md) defines the subsequent milestones.

The diagnostics panels belong to the workbench. Problems must display actual errors associated with the relevant action or model. Output must present actual execution results and progress. Communication must present observed SolidCraft exchanges, without authentication data. These panels must not imply that unavailable information has been collected.

Do not restart the GUI, add another framework or optimize speculative infrastructure as a substitute for completing the product.

## References

- [Previous workbench design](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/docs/design.md)
- [Previous user manual](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/docs/user_manual.md)
- [Current development plan](../plan.md)
- [Build and CI architecture](build-ci.md)
- [Rejected delivery design and required correction](../dhf/changes/0023-rustpython.md)

### Retained Run context

I039 adds explicit sharing of one selected completed Run or Apply observation from the existing Runs panel. The Assistant draft rechecks exact source and retained record before sending; its preview includes the selected bounded observation. Source and API selection remain separate. Result-only context does not bind source proposal authority or grant CAD access. Diagnostic text can contain local paths or source text; the preview is not a redaction guarantee. See [I039](../dhf/changes/0039-run-result-context.md).
