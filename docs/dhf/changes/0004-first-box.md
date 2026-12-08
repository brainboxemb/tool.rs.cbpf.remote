# I004 — First CAD model

Issue #11. Create a 20 × 30 × 40 mm box using SolidCraft commands from Rust.

## Design

Use the I003 TCP connection and the existing JSON library. The command `cbpf-remote --solidcraft-box PORT TOKEN_FILE` connects to the running desktop, lists open documents, creates a new tab with file.new, checks that the returned ID is new and measures the empty tab. Run solid.box with length 20, width 30 and height 40. Send the returned document ID in the engine.execute request parameters for both geometry and inspection. Measure the result with inspect.measure. Activate the new tab and leave it open. Do not save or reopen a file.

Stop on a failed request. Do not retry a write, roll back or close a tab automatically. A failed operation may leave a partial new tab. Use the existing two-second connect/read deadline for short reads and ten seconds for model commands. This is a fixed example, not a general modeling API or a concurrent editing guarantee.

## Acceptance

- Actual desktop on Linux and Windows: one new tab, one closed body, bounding box [0,0,0] to [20,30,40] mm (0.001 mm tolerance), volume 24000 mm³ (0.001 mm³ tolerance). The new tab is active and unsaved.
- Independent Python socket client checks the original document's geometry and revision before and after the operation. Seed the original with a different box to make preservation meaningful. Independently measure the new tab.
- Check that an unknown document ID is refused and does not change either tab. Test the exact targeted wire request and that a failed write is not retried.
- Run the existing I003 connection and refusal tests in the same desktop session. No new runtime, dependency, script or desktop setup.
- Record command times, Cargo and total CI times and the post-merge DEV result. Retain the existing artifact and add the measured box evidence.

## Source

SolidCraft 0.57.0 control protocol and solid.box guide. The older Remote desktop probe already observed the engine.execute params.document field for background measurements; I004 checks the direct write route independently.
