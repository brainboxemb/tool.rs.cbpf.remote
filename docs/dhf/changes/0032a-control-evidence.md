# I032a — Direct control failure evidence (#114)

## Purpose
The direct read-only SolidCraft check has intermittently exited after about two seconds on Linux, most recently in I032 permanent DEV 48554486515. The reference seed succeeded. The failing application stderr is lost by capture_output=True when measured raises. Establish the missing diagnostic evidence; do not speculate about a protocol defect or change timeouts.

## Change
Use the existing verification module and timing helper. For direct control check and automatic discovery, retain bounded redacted stdout/stderr on CalledProcessError or TimeoutExpired, then re-raise the same failure. Redact the known token case-insensitively and any long hexadecimal text as in desktop failure logs. Preserve success behavior, exit status, single attempt, application command and timeout. No extra logging in the product and no retry of CAD commands.

## Acceptance
Python tests exercise failed and timed-out subprocesses, redaction, bounded retained text and propagation of the original exception. Existing verification gates must remain unchanged. The test only proves failure evidence retention, not resolution of the intermittent hosted failure. Keep the change independent of I033.
