# CBPF Remote — product purpose and architecture baseline

**Status:** Review draft. The product direction comes from the maintainer's instructions. The component boundaries and integration sequence below are proposed for review, not a new approved implementation. No product code is changed by this document.

## 1. Purpose

CBPF Remote is a desktop workbench for creating, editing, running and inspecting CBPF Python CAD models with SolidCraft.

The user works in Remote to develop the model source. CBPF defines modeling semantics and translates native CAD operations. SolidCraft creates, displays and manages CAD geometry. Remote provides the editing experience, connects the source to the CAD session, and presents the results.

The new application is a clean engineering rebuild of that workbench. It is not a new GUI concept, a Python runtime product, a CAD engine or a collection of demonstration commands. The previous application provides the functional and user-interface reference. Rebuild implementation boundaries where necessary, without unnecessarily redesigning the established user experience.

## 2. Product requirements

- Deliver one self-contained Windows executable, `cbpf-remote.exe`, containing RustPython, CBPF and the required standard library. The installed SolidCraft desktop is external to Remote.
- Do not require a separate worker executable, runtime directory, system Python, CBPF checkout, Forge Runtime or Wasmtime.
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
| Menu, toolbar and editor | File actions, source editing, Run, theme and status | Basic window, toolbar and source editor exist. Full parity has not been assessed. |
| Documents | Multiple tabs, dirty state, guarded open/save/close | Single buffer in DEV; I024 has a multi-tab candidate. |
| Explorer and projects | Browse local model files and open project descriptors | Not yet integrated; previous implementation is the reference. |
| Model execution | Execute selected source, preserve existing CAD work, show result | Box, Sphere and Cylinder verified through the historical worker package; delivery design rejected. |
| Problems and output | Source-linked diagnostics, execution output and communication | Basic output exists; full diagnostics behavior not established. |
| Runs and parameters | Run history, confirmed values and pending edits | Not yet integrated. |
| API reference | Search the matching CBPF modeling API | Not yet integrated. |
| Assistant | Optional docked or separate window, explicit model access | Later scope; prior preview had separate qualification limits. |

This table is a source and documentation inventory, not a completed visual inspection or code-reuse assessment. The previous interface is the reference; the target feature scope and acceptance order need review. No new layout or toolkit is proposed here.

## 4. Proposed software responsibilities

```text
CBPF Remote (one application executable)
    |
    +-- Workbench presentation
    |      menus, editor, explorer, diagnostics, parameters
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
| CAD session | Owns the connection, native command authorization and target document lifecycle. |
| Control protocol | Performs authenticated, bounded request/reply communication. Does not interpret geometry or presentation. |

These are logical responsibilities, not separate processes, distributable programs or a requirement to create a crate for every row. The internal execution lifecycle, cancellation mechanism and resource embedding are still open design work under I026. Do not implement an unreviewed substitute for the rejected separate runtime.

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
Forward native CAD commands to SolidCraft
        |
        v
Report success or failure for that source revision
```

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

Retain the previously stated prepared-environment build/test objective of less than ten seconds as a tooling goal, not a claim about total hosted CI or the future single-executable build. Agree representative models and product latency targets before optimizing. Use the same workload and configuration when comparing results.

Keep independent state, protocol and execution tests fast. Use the actual SolidCraft desktop for geometry checks. Full delivery qualification must exercise the exact executable on Windows and record individual test outcomes and limitations. Manual GUI acceptance remains distinct from automatic smoke tests.

## 7. Recovery sequence for review

1. Review the product purpose, existing workbench and the approved one-executable requirement. Identify suitable existing code rather than designing the GUI again.
2. Review the application architecture and define the internal execution, resource and failure contracts. No new delivery mechanism is accepted by this document.
3. Reconcile outstanding I024 and I025 work against those contracts. Reuse independently useful work; do not merge changes that extend the rejected architecture merely because their CI is green.
4. Implement a complete representative editing-to-CAD workflow in the existing workbench style. Verify user-facing behavior, actual model geometry, the single executable and its test report.
5. Extend remaining features by coherent user workflows, keeping the same architecture and measuring feedback.

Do not remove the historical implementations or evidence during the review. Do not restart the GUI, add another framework or optimize speculative infrastructure as a substitute for completing the product.

## References

- [Previous workbench design](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/docs/design.md)
- [Previous user manual](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/docs/user_manual.md)
- [Current development plan](../plan.md)
- [Build and CI architecture](build-ci.md)
- [Rejected delivery design and required correction](../dhf/changes/0023-rustpython.md)
