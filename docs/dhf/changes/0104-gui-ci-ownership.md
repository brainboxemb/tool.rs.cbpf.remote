# I104 — Separate GUI verification from the secure engine (#274)

## Goal
A change to the ordinary GUI verifier must not start Secure Engine builds. Keep both tracks for shared or unknown code and do not weaken either track's tests.

## Change
The secure-engine task currently imports the GUI verifier through the CI entry point and the shared desktop fixture, and constructs GUI settings before task selection. Move GUI import and configuration into the selected GUI task and the Standard-only Assistant fixture. Reuse the same prepared GUI executable for the GUI and connected Standard control checks. Keep the desktop fixture, report and other shared tooling at their existing conservative scope. After removing the GUI dependency, classify the GUI verifier as Standard-owned: build, test, GUI and real connected control checks on both platforms. Stable promotion expands this to full Standard. A mixed GUI and guest change still runs both tracks. No timeout change or new dependency.

## Acceptance
A fresh interpreter rejects any GUI-verifier import while running the secure-only task owner with stubbed engine checks; no Mesa settings are needed for that task. Verify the exact secure validation and desktop calls. Test the resolver for GUI-only PR, DEV and MAIN, mixed guest changes and shared changes. All existing module tests and both-platform Standard and Secure Engine checks remain required for this shared CI change. The next GUI-only verification change should plan exactly two Standard jobs.
