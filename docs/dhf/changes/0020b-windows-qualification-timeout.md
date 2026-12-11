# I020b — Complete cold Windows qualification (#192)

## Goal

Allow an ordinary cold Windows runner to finish the unchanged required qualification and upload the executable-specific evidence instead of reaching the job ceiling while compiling.

## Proposed correction

Keep the existing workflow, task resolver, runner, cache, artifact contents and test matrix. Increase only the Windows build-job ceiling from 20 to 35 minutes. Linux and the planner retain their existing limits. The ceiling is not a build-time target and does not add time to a successful warm run. No required check is removed or skipped. No new cache or external runner is introduced.

Do not interrupt the active I045b retry. Apply this correction only if the existing ceiling remains the blocker.

## Acceptance

- The exact Windows cold candidate finishes all selected checks and uploads the executable-specific test report.
- The build records preparation, cache state, compilation, tests and actual CAD evidence as before.
- Linux retains the 20-minute ceiling, and the planner retains five minutes.
- Failed tests still fail qualification; the longer ceiling is not a substitute for a passing build.
- Compare actual cold and warm durations; no performance claim without measurements.

## Evidence

See issue #192 for the measured earlier cancelled Windows jobs. The proposed correction is not qualified yet.

The retry on I045b commit `dcff5d2d` (job 150049049356) passed compilation, Rust tests, GUI smoke and the real-CAD WASM fixture, then was cancelled during product CAD verification at the 20-minute ceiling. Apply the correction on the I045b candidate; no product code change is included in this correction.
