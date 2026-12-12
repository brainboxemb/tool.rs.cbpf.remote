# I040 — Reuse hosted Linux package setup (#129)

## Goal
Prevent the known missing package-index failure from stopping real GUI and SolidCraft checks when a hosted runner can recover by refreshing its index. Do not weaken acceptance or alter the application.

## Evidence
I031b permanent Linux job 149171138470 and I039 PR job 149318356366 both failed before GUI/control verification because apt-get could not locate libxkbcommon-x11-0. The I031b targeted retry passed. SolidCraft package setup already uses one index refresh and one installation retry after a failed installation.

## Change
Extract the existing SolidCraft installation sequence into a shared verification function. Use it for GUI setup and SolidCraft package setup. Preserve the package lists, command arguments, existing first-attempt behavior, Windows and local setup, and failure propagation. Do not add a dependency, workflow step, retry of CAD commands, or a new build framework. An index refresh is conditional, not a routine cost. Record the first failure and fallback in the existing command log; time remains included in the existing setup measurement.

## Verification
| Input | Expected |
| --- | --- |
| First install succeeds | Exactly one install; no update. |
| First install fails, update and second install succeed | Exactly install, update, same install, in order. |
| Update fails | Original setup fails; no second install. |
| Second install fails | Setup fails; no further retry. |
| GUI Linux CI setup | Uses same required package and shared helper; no local/Windows behavior change. |
| Real Linux GUI and control | Existing full checks pass; no test assertion removed. |

The deterministic subprocess tests prove the bounded recovery path, not availability of a live package mirror. Record actual hosted behavior separately. I039's same-revision retry remains separate.

## Implementation checkpoint
Initial plan run 48595267428 refused the temporary scope because product checks require build. Corrected the branch selection to include build and integrated qualified I039 before the next attempt; no change to the resolver or test expectations.

## Integration

PR #130 and permanent DEV passed both platforms. See [I040-01](../reports/I040-01.md) for the actual recovery observation and measured mirror delay.
