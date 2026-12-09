# I009 — Create a test box from the GUI (#20)

## 1. Purpose

Allow a connected user to create the existing test box without blocking the interface or changing existing documents.

## 2. Change and requirements

Add a CreateBox command to the connection service. Enable it only when connected. While modeling, reject competing commands. Reuse the I004 document and geometry sequence; the GUI must not own the socket or construct protocol messages.

Return the measured result and target document. Failures identify the failed step, the known or unknown document ID, and a safe reason.

| Failure | Meaning |
| --- | --- |
| NotSent | The request was not transmitted. |
| Refused | SolidCraft returned a valid error. |
| WriteOutcomeUnknown | The write might have reached SolidCraft. |
| ReadFailed | A read or transport failed. |
| VerificationFailed | The returned result did not meet the expected geometry. |

Never retry an uncertain write or delete a partial tab automatically. Redact tokens and limit diagnostic text. Retain the two-second read and ten-second model deadlines; stop between exchanges.

## 3. Acceptance criteria

- The GUI enables the action only when connected and remains responsive. Pending commands cannot be submitted twice.
- Mock tests verify exact targeting, failure classification, safe diagnostics, shutdown and no retries.
- Independent desktop checks on Linux and Windows confirm one new closed, active unsaved 24,000 mm³ box with bounds [0,0,0]–[20,30,40] mm; use the I004 tolerances.
- The original 210 mm³ body and revision remain unchanged; an unknown target is refused. Existing CLI and connection tests pass.

## 4. Status and verification history

Historical fixed-model fixture, not a general modeling API. See [I009-01](../reports/I009-01.md). Manual interaction is separate from automated GUI/worker checks.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0009-gui-cad-command.md).
