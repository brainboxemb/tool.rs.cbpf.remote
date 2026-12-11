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

## Additional measured Linux fixture limit

I045b's first Linux job 150049136974 completed the full SolidCraft desktop fixture in 271.347 s. The unchanged product in job 150063804105 reached the 300 s outer Xvfb fixture deadline after all eleven model cases had succeeded but before GUI Run/Apply completed. Individual model CLI process times increased from about 11–12.6 s to 13.8–15.2 s, not a CAD assertion failure. Each CLI process compiles its own trusted embedded guest. Keep the existing per-request and per-case limits; increase only the aggregate WASM desktop fixture ceiling on Linux from 300 to 420 s. Leave the non-WASM fixture at 240 s. This is a finite qualification ceiling, not a performance target or a change to product Run/Apply. Do not remove any checks. The Windows desktop fixture is already invoked directly and is unaffected by this particular outer timeout. Do not cancel the still-running Windows qualification merely to apply this Linux correction.
