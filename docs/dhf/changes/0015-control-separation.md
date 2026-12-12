# I015 — Separate transport from CAD verification (#39)

## 1. Purpose

Make the SolidCraft protocol library independently buildable and remove fixed test geometry from its production code.

## 2. Change and requirements

| Component | Responsibility |
| --- | --- |
| Control crate | Authentication, TCP framing, request IDs, deadlines, reply limits, redaction and request outcome. |
| Application connection | Own the socket and serialize commands. |
| Box fixture | Create and measure the historical test body; own fixture-specific timing. |
| CLI and GUI | Present the validated result. |

The control library accepts a generic command name, JSON parameters and optional target. It does not interpret Box geometry, own documents or format UI output. Keep one Cargo-generated lock and a separate package-specific test. Do not introduce retries or new external dependency identities.

## 3. Acceptance criteria

- The transport source contains no fixed Box model, fixture metrics or UI dependencies.
- Independent tests cover authentication, IDs, refusal, malformed/oversize replies, deadlines, disconnect, uncertainty and redaction.
- Preserve fixed-box behavior, CLI fields and derived GUI measurements. The original geometry and revision remain unchanged.
- Linux and Windows pass the standalone transport tests, actual desktop box verification and application regression.
- Record cold, warm and changed-library builds; demonstrate independent transport scope.

## 4. Status and verification history

Historical transport refactor. The Windows regression exposed CRLF expansion at the existing Python output boundary; it was corrected without raising the limit. See [I015-01](../reports/I015-01.md).

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0015-control-separation.md).
