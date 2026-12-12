# I032 — Read-only source Run History (#109)

## Purpose
Restore the original Remote Runs panel. Use the existing source tab, submitted action ID and returned result as authority. Reference [change 0208](https://github.com/brainboxemb/tool.cad.forge.remote/blob/6a236ac32bbc6cfce22b17c67fce7bf1191732b3/docs/changes/0208-run-history.md) and its read-only picker, not the former runtime or workspace architecture.

## Scope
Retain the newest 16 accepted Run and Apply submissions globally in memory. An accepted submission has the existing monotonically allocated client action ID, captured exact source tab ID/path/text, kind, requested Apply values and submission time. Share the existing source snapshot and result with the live View; repeated Apply shares the same source. No second execution, payload copy or persistent log. Release the oldest record at capacity; report that older records were omitted. A closed source tab is no longer selectable, and reopening a file has a new tab ID. Restart clears history.

Complete only the matching accepted action using the existing worker event. Pending, successful, failed and parameter observation unavailable remain distinct. A failed operation does not imply no CAD side effects; preserve the worker diagnostic and mark geometry/parameters unavailable. Keep confirmed parameter observations, independently measured geometry and confirmed Apply changes from the returned result. Filter the existing bounded communication trace by action ID, with omission/unavailability indicated; do not retain another trace. The elapsed time is submission to completion as observed by the GUI; also display the existing worker measurement.

## Interaction
Runs shows the active source tab's records newest first. Default to the newest unless the user selects a retained earlier entry; a new accepted action selects itself. When the source tab changes or the selection is evicted, fall back to newest for that tab. Use the existing exact source equality check; saving with a different path or editing source makes an earlier record older, restoring exact source/path makes it current. Show read-only retained results, not live CAD. Do not alter the editable parameter binding or existing Output, Problems, Communication panels. No rerun, restore, run comparison, persistence or new dependencies in this slice.

## Acceptance
Unit tests cover pending/completed/failed action matching, active tab filtering, current/older source, bounded retention and selection fallback. Native GUI smoke uses the three existing Run/Apply results from parameter_box; independently compare document IDs, measurement and parameter values to the existing fixture evidence, switch source tabs and select earlier/current entries without issuing CAD commands or editing source. Extend the existing Python verifier/report rather than add infrastructure. Preserve existing parameter Apply and source safety tests on Linux and Windows.

## Status
Design recorded before implementation. I031b merged; its independent permanent qualification is still running. No dependent merge until that gate passes.
