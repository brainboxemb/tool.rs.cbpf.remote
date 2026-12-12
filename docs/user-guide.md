# CBPF Remote — User guide

This guide describes the ordinary workbench, model execution, parameter editing, project navigation and session run history. It does not claim that every feature of the previous Remote is available. The [development plan](plan.md) lists the remaining work.

## 1. Start the workbench

Extract the qualified Windows ZIP and run `cbpf-remote.exe`. RustPython, CBPF and the required standard library are included. No second executable, separate runtime directory or system Python is required. The ZIP also contains an executable-specific test report.

Start the installed SolidCraft desktop with its local control channel enabled. In Remote, choose **Connect**. Local session discovery is the default. Use **Settings…** or **Tools > Connection settings…** only if a manual port and token-file path are needed. The status bar shows the last observed connection state.

## 2. Open and edit source

| Action | Menu / shortcut |
| --- | --- |
| New independent source tab | File > New, Ctrl+N |
| Open Python source | File > Open…, Ctrl+O |
| Save selected source | File > Save, Ctrl+S |
| Save under a different name | File > Save As… |
| Close a source tab | × on its tab; File > Close tab or Ctrl+W for the selected tab |
| Clipboard | Edit > Cut, Copy, Paste; Ctrl+X/C/V |

Open a saved file or create a new tab, enter CBPF source and edit it. The gutter shows logical source line numbers, including blank lines; it follows the source when scrolling. Each tab retains its own text and dirty state. Opening a source already open selects its existing tab instead of replacing its unsaved text. A clean tab closes immediately; a dirty tab asks Save, Discard or Cancel. Closing an inactive tab preserves the active source. Closing the final tab creates a fresh blank buffer. Closing a source tab does not close its SolidCraft CAD document. Exiting with unsaved changes also requires an explicit decision. Opening source does not execute it.

Example:

```python
from cbpf import Box

model = Box(20, 30, 40)
```

With a connection, select **Run**. Remote uses the selected editor text, including unsaved edits. The CAD result appears in a new separate unsaved SolidCraft document. Earlier documents and saved source are not deliberately changed. CBPF owns model semantics and SolidCraft executes the document-scoped commands. Compilation failures before document creation report that no CAD document was created. Failures after creation may leave a partial new document; Remote does not retry writes or automatically close or roll back the document.

## 3. Explorer

Choose **File > Open Folder…**. On Windows this opens the folder picker; on Linux enter a path in the workbench prompt. The left Explorer lists directories before files. Expand directories and double-click a Python or YAML file to open it in a text tab. Double-click `proj.yml` to edit its YAML; right-click it and choose **Open Project** to load the project and open its selected entry, without running it. Use the left Activity Bar to switch between Explorer and Project. Use **Refresh** to rescan after external filesystem changes. Use **Hide** or **View > Toggle Explorer** to control visibility.

Scanning happens outside the GUI frame. It is bounded to 4,096 examined entries and 24 directory levels. Symlinks, directory junctions and common generated directories are excluded. Incomplete scans are indicated; a failed refresh reports a problem and retains the previous inventory.

Use **File > Open Recent** to reopen a previously opened folder, project or Python/YAML file. Successful opens move to the top of their group. Use × to remove an item or **Clear Recently Opened** to clear the local history. Reopening does not run a model or save source edits.

## 4. Project settings

The Project icon in the Activity Bar opens the project settings pane, independently of Explorer. A single-entry project shows a Default target without changing its descriptor. Choose **Add target** to add a second named target; edit its name and entry, reorder or remove targets, and save settings explicitly. Removing an added target and returning to the original single Default target restores the original single-entry format. The **Target** dropdown opens the selected entry while retaining other editor tabs. Target selection does not run or save a model. Named target execution remains blocked until project import and source admission integration is complete.

For the catalog HUB75 Frame Coupler, save the following as `models/components/hub75_frame_coupler/cbpf/proj.yml`. The paths correspond to the ten published catalog entries; the shared Python modules are in the descriptor directory.

```yaml
schema: 2
import_paths: ['.']
targets:
  - {name: Center, entry: center/variants/plain.py}
  - {name: Edge, entry: edge/model.py}
  - {name: Corner Left, entry: corner/left.py}
  - {name: Corner Right, entry: corner/right.py}
  - {name: Edge Tube Rail, entry: edge/tube.py}
  - {name: Corner Left Tube Rail, entry: corner/left_tube.py}
  - {name: Corner Right Tube Rail, entry: corner/right_tube.py}
  - {name: Edge Tube Receiver, entry: edge/tube_receiver.py}
  - {name: Corner Left Tube Receiver, entry: corner/left_tube_receiver.py}
  - {name: Corner Right Tube Receiver, entry: corner/right_tube_receiver.py}
```

The example is a project selection configuration, not yet verified model execution.

Schema 1 describes one entry script and an ordered list of relative import paths:

```yaml
schema: 1
entry: model.py
import_paths:
  - ../../../components/**/cbpf
```

Use **File > Open Project…** to open an existing descriptor and its entry source. To create a descriptor, first save the Python source, then choose **File > Create Project…**. An existing descriptor is not overwritten by Create. **View > Project Settings…** or the Project icon opens the settings pane. Opening a Python file from File, Explorer or Open Recent associates the nearest project within the selected workspace (or the file directory if no workspace applies) and selects an exact matching target. Opening a helper retains the current target in the same project. An ordinary Python file without a descriptor can still be opened independently. No Open action runs a model.

Selecting an existing Python editor tab, or closing the active tab and revealing another Python tab, also updates the associated project and exact target. YAML and standalone tabs do not activate a different project. A dirty project switch uses the same Save, Discard or Cancel decision. Cancel leaves the source tab selected; activate its associated project before Run.

The Project pane shows a compact project name, the descriptor path on hover, and an **Open proj.yml** button. Click a saved target to open its Python entry. The YAML text tab and graphical form synchronize after successful saves. Save or revert the graphical draft before saving the same descriptor as text; save or discard the text draft before saving the graphical form. Invalid YAML can be saved as text for repair, but cannot be used for Run. An external YAML change is not overwritten by an older draft.

In the Project pane, edit Entry, add paths or browse to folders, reorder or remove import paths, then choose **Save** or **Revert**. Switching projects or targets with unsaved settings offers **Save**, **Discard** or **Cancel**. Save must succeed before the requested action proceeds. An external-change save failure keeps the draft and decision. Cancel retains the draft and current project; an already-opened Python source remains in its editor tab. Save is explicit, checks for an externally changed descriptor, and rewrites changed settings as standard YAML (comments are not preserved when changed). The descriptor does not grant permission to execute imports. For CAD catalog projects with sibling component imports (for example `../../../components/hub75_panel/cbpf`), first use **File > Open Folder…** to select the catalog repository root, then choose Open Project for the model's `proj.yml`. A project file does not automatically widen the selected workspace. The current development version still refuses execution of configured imports and named targets until the remaining execution changes are integrated. Entry must be a relative Python file inside the project; configured import paths are retained for later execution support. Running with unresolved configured import paths is refused, rather than silently ignoring them.

## 5. Parameters

After Run, select **View > Parameters** or the Parameters tab in the bottom dock. The table shows confirmed SolidCraft expressions, evaluated values, units, comments and reverse dependencies from the exact generated document. Use Named/Dimensions, Key and the filter to browse it.

Independent numeric user parameters have a New value control. Derived formulas, text and driven dimensions are read-only. Pending changes are not CAD values. **Revert pending** discards them. **Apply to new CAD tab** runs the same captured source into a distinct tab and applies the desired numeric values together. The original source, previous CAD tabs and earlier applied values are retained. Apply refuses stale source/document observations and reports failed rebuilds; a failed Apply can leave a partial new tab. Pending changes block unrelated source/connection actions until applied or reverted. A normal new Run uses the Python defaults.

## 6. Runs

Choose **View > Runs** or the Runs tab in the bottom dock. The active source tab's retained Run and Apply submissions appear newest first. Select an earlier entry to see its recorded geometry, confirmed parameters, requested and confirmed changes, diagnostic and available communication rows. Current or older source refers to exact captured text and path, not to the current CAD document. Failed or pending entries have unavailable observations. A parameter read failure can coexist with a successful measured model. Browsing does not execute the source or change the editable Parameters panel. History retains up to 16 accepted actions across the session; older entries are omitted. Closing a source tab or restarting Remote removes access to those entries. Communication rows can be cleared or omitted independently.

## 7. API reference

Choose **Help > CBPF API reference…**. The browser uses the generated reference for the exact CBPF source included in the executable. Search by name, operation ID, signature or category; choose the specific entry when several methods have the same name. The selected entry shows its signature, description, parameters, return type and examples. Geometry value types are included. Copy signature or example to the clipboard explicitly; browsing does not run code or change your model. The step and source revision are shown. If source identity was not verified at build time, the browser reports that the reference is unavailable instead of offering mismatched entries.

## Assistant — local agent chat (I034)

Choose **View > Assistant…**. Refresh detects known local ACP adapter files; detection is not a provider compatibility test. Select an installed adapter, or use Add agent to configure an absolute executable and one argument per line. Profiles are kept only for this application session. Windows batch wrappers are not run through a shell; known supported npm shims resolve to the installed Node executable and validated script entry. Other adapters need an explicit executable profile. No automatic installation or provider login is performed.

The optional working directory must be absolute; if empty, the application directory is used. Connect launches the selected local process. Provider-supplied settings appear when offered. Send a message, read streamed text, use Stop to cancel a turn, and Disconnect to end the session. Closing the Assistant also disconnects. Dock/Undock moves the same conversation between the workbench and an independent window where supported.

Ordinary chat sends only the question. To include the selected model, use **Include active source**; the exact unsaved editor text is captured. Open **Help > CBPF API reference**, select an entry and choose **Add to Assistant** to include its version-matched documentation. Review the exact message preview before Send. You can remove entries or recapture changed source. A stale capture or message over the 16 KiB text / 32 KiB serialized request limit is refused without disconnecting the agent. Accepted context is cleared for the next turn. No CAD state or automatic file/terminal grants are sent. The selected agent itself runs with your ordinary OS permissions; this is not a sandbox. Keep credentials out of prompts and arguments. Source application is a deliberate local action; CAD Run remains separate.

When a normally completed reply to a shared source contains a complete Python code block, **Review source** opens a read-only proposal for that exact original source. Choose the specific block; a second proposal requires dismissing the first. The review shows original and complete replacement. If the editor changes, the review reports the mismatch; it is current again only when the exact captured tab, path and text match. Cancelled or incomplete replies, unshared source, other languages and evicted turns cannot create a proposal. Dismiss or disconnect clears the proposal. The changed-range summary identifies identical prefix/suffix lines and the changed middle; it is not a minimal diff. Choose **Apply to editor (without save or run)** only after reviewing the complete replacement. This changes the active unsaved buffer, preserving the existing path and saved file. Undo and Redo use the ordinary editor history. Stale, blocked and replayed approvals are refused. No CAD execution or save follows acceptance.

## 8. Diagnostics and appearance

Use **View > Problems**, **Output** or **Communication**, or select the diagnostics tab. Problems shows recorded action failures, not automatic syntax analysis. Output shows the actual source action and run result. Communication shows observed CAD request IDs, operations, results and durations, not credentials. The panels can be collapsed, expanded, copied or cleared. Use the Light/Dark button to change the theme.

## 9. Current limits and verification

- I030r forwards the actual CBPF commands without operation-specific translation or validation in Remote. Representative verified models include parameter_box, sketch_plate, independent_bodies and the standalone FlexBenchDog, alongside earlier regression examples. These tests do not cover every CBPF API. Document/global actions and external file access remain restricted; configuration, drawing and rule-library scope require boundary review. Configured project imports and broader Assistant authoring remain separate milestones. Parameter editing supports independent numeric user inputs; formula or source editing is not implicit.
- Run trusted local Python only. The interpreter is not a security sandbox.
- The automated checks exercise the actual window, project descriptor save and refresh, independent editor tabs, clipboard, both palettes, and real SolidCraft geometry. The physical Windows folder/file dialogs and mouse-driven Explorer navigation still need manual acceptance. See the ZIP's TEST-REPORT.html for the exact executable's results rather than assuming every build of a source revision has passed those checks.

### Retained Run result in Assistant

Open Runs, select a completed Run or Apply that still matches the active source, and choose **Add result to Assistant** when connected. The draft includes only that retained result; source and API context remain separate. The exact preview includes recorded diagnostics, which may contain local paths or source text. Review before sending. Pending, stale or evicted results and oversized messages are refused. No live CAD access or automatic Run is granted.

### Source revision identity

Changing source text (including Undo/Redo), discarding changed text, or changing the file path invalidates previous source captures. Restoring identical text does not restore an earlier revision. Retained Runs remain readable, but Run the current source before applying parameters or sharing a current result; recapture source and request a new Assistant proposal after an edit. Selecting another tab and returning without editing does not invalidate its revision.
