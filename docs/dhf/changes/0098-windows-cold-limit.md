# I098 — Bounded Windows cold CI limit

## Goal

Allow Windows cold builds to finish the required checks and upload evidence, without relaxing tests or delaying the ordinary Linux build.

Issue #192. Main promotion #251 run 48989871008 attempt 1 reached the 20-minute job limit after a 770.828 s Standard cold build and successful application checks. The Windows secure-engine job also timed out after completing its CAD checks. Attempt 2 completed Standard; job 150689018495 completed a 536.406 s guest build, 346.750 s validation, 112.156 s command probe and 98.312 s live CAD fixture, then was cancelled while finalizing artifact upload at 15:53:59 UTC. A failed/cancelled job cannot satisfy release checks.

## Change

Set the hosted Windows build-job ceiling to 35 minutes, as proposed in #192. Keep Linux at 20 minutes, planner at five minutes, separate tracks, cache policy, task resolver, tests, artifact uploads and product deadlines unchanged. This is a failure ceiling, not a performance target. No new runner, cache, or build system.

## Verification

Run the existing required CI checks for the exact change. Inspect both Windows jobs, artifact completion and their timing. Recheck full stable promotion separately. The acceptance criterion is successful required tests and evidence upload; the ceiling alone does not establish a performance improvement or release acceptance.
