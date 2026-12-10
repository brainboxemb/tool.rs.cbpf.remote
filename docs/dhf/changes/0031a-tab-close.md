# I031a — Close editor document tabs (#107)

## Purpose

Restore the standard close control on each Python source tab. The maintainer could not close a document from its tab; the existing renderer only presents selectable names.

## Change

Route each visible × button and the existing menu/keyboard close action to the same editor close workflow. Use stable tab IDs. Closing an inactive clean tab must preserve the active tab; closing the selected tab selects its neighbor. Closing the last tab creates a fresh blank buffer. Dirty tabs require an explicit Save, Discard or Cancel decision. Save uses the existing file-save behavior, including the native Windows save dialog for unnamed files; on Linux require a new path for an unnamed file. Failed or cancelled saves retain the buffer. No CAD command, new dependency or change to execution architecture. Honor the existing edit and modal guards.

## Acceptance

- Unit tests cover close by ID, active selection, dirty refusal, explicit discard, failed save and last tab.
- Render the close buttons in the actual workbench; exercise the rendered button and decision flow in GUI input tests. Qualify on Linux and Windows with existing workbench and CAD regressions. Physical file dialog acceptance remains manual.
- Update the user guide and link this correction from the original editor change. Preserve source files and earlier CAD documents.

## Status

Design recorded before implementation. Qualification pending.
