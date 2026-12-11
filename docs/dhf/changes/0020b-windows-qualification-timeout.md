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

## Qualification observations and Linux correction

On unchanged product head `05b5a554b0dd`, Windows job 150063804273 completed successfully and uploaded executable artifact 16536992758, including the live CAD fixture (81.796 s) and actual GUI parameter Apply (36.016 s). The same run's Linux job 150063804105 reached the 300 s aggregate Xvfb fixture deadline after all eleven model cases succeeded, before completing GUI qualification. The earlier complete Linux fixture on job 150049136974 took 271.347 s. Keep individual request and case limits and all checks unchanged; increase only the aggregate WASM desktop fixture limit on Linux from 300 to 420 s, leaving non-WASM at 240 s. This is not a product execution deadline or performance target. Qualify the resulting exact revision on both platforms before acceptance.
