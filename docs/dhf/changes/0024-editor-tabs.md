# I024 — Independent editor tabs (#71)

## 1. Purpose

Restore multi-file editing without reintroducing the previous Runtime or project framework.

## 2. Change and requirements

Each tab owns its file path, source text, saved text and stable identity. New creates a tab. Open selects an already open file without replacing its unsaved text, or opens a new tab. An initial empty tab may be reused. Canonical paths prevent ordinary duplicate paths and symlink aliases.

Save and Save As affect only the selected tab. Refuse a Save As destination already open in another tab. Preserve unsaved changes on failure or cancellation. Use the existing Windows file dialog and Linux path dialog. Closing a dirty tab requires confirmation; closing the last tab creates a fresh blank tab. Application close checks all tabs.

Run captures the exact source and its tab identity. The result names the originating source, including when that tab is changed, closed or inactive. File and edit actions are disabled while a CAD command or modal dialog is pending. No parameter or project support is added.

## 3. Acceptance criteria

- State tests cover independent dirty buffers, duplicate open, failed open, Save As collision, close and run source identity.
- Actual GUI execution on both platforms runs an unsaved second tab while the first remains dirty.
- Verify geometry independently and preserve original files and CAD documents.
- Manual dialog and visual acceptance remain separate.

## 4. Status and verification history

The direct tab close affordance and shared Save/Discard/Cancel workflow are specified by [I031a](0031a-tab-close.md).

Integrated through I026, rather than merging the older separate-runtime candidate. Both platforms passed the integrated checks. Hard-link aliases and external concurrent file changes are outside the verified scope. See [I026-01](../reports/I026-01.md) and [original I024 document](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/365353a6c3fe1b4fff57bd0b5fcf26c908b321c3/docs/dhf/changes/0024-editor-tabs.md).
