# I021 — Desktop workbench corrections (#62)

## Goal

Restore basic editor usability after the first manual Windows acceptance. The maintainer observed a console window, red duplicate ScrollArea ID B87B, and Open failing with a missing path. The current two-column diagnostic form is not the former Remote workbench. Use old Remote 6a236ac32bbc6cfce22b17c67fce7bf1191732b3 as user-interface reference, not as implementation/runtime dependency.

## First repair

- Windows executable uses GUI subsystem; Python console children use CREATE_NO_WINDOW while keeping redirected streams. Preserve existing CLI/smoke exit and output contracts; verify the PE subsystem.
- Editor occupies the central area, with File menu/toolbar, connection and execution settings in a separate window, and run output/status at the bottom. Diagnostic box remains a verification command, not the main action. Each scroll area has an explicit unique ID.
- Open/Save As on Windows use a native file chooser. No implicit file read on button click with blank path; cancel is a no-op. On Linux use an explicit path dialog for this first step. Reuse an existing locked windows-sys version, Windows-only, for the narrow common-dialog API; no new resolved package graph. Native dialog integration is isolated from model execution. Failed opens/saves must not replace the active file identity. Dirty source cannot be discarded implicitly. Ordinary Save uses the selected path; new document Save chooses a path.
- Keyboard commands and close protection are part of the editor repair; no fake buttons for unsupported features. Current trusted single-buffer/Box limitations remain. Automatic token discovery, interpreter distribution, multi-tabs, explorer, parameter panel and theme/usability parity require separate acceptance. No copied old Runtime or application code.
- Qualification: file-state unit tests, Windows PE subsystem, redirected CLI and existing actual GUI/CAD regression on both platforms. Native file picker manual acceptance is separate; don't claim it was tested by an automated direct View action. Cargo.lock direct Windows edge changes the image identity; native fallback until the build pin is independently qualified for changed inputs. No arbitrary new infrastructure.

I018 primitive expansion stays separate; do not merge its failed cylinder qualification into this repair.
