# I100 — Project pane and Activity Bar (#267)

## Goal
Opening a project loads its model without opening an editing dialog. Provide a persistent left Activity Bar to switch between Explorer and Project, with connection settings at the bottom.

## Change
Reuse the existing project settings form and Explorer inventory. The two resizable side panels are mutually exclusive. Opening a descriptor from Explorer, File or Recent opens its selected entry without executing it or showing the settings form. Explicit View > Project Settings selects the Project pane. Preserve the existing Explorer root when it contains the project. Display ordinary Windows paths without the extended prefix; use text buttons for target reorder controls until native icon rendering is added. Do not remove the dirty or external-change guards. Rendering must not change unchanged settings. No execution or admission changes. Automatic association when opening Python and a Save/Discard/Cancel project switch are separate follow-ups.

## Acceptance
Open schema 1 and 2 descriptors via the ordinary owner, verify clean settings and selected entry, render the Project pane in both themes and verify unchanged settings and descriptor bytes. Preserve existing dirty settings protection and editor buffers. Run Standard build/test/gui on Linux and Windows; manual visual acceptance remains separate. No new dependencies.
