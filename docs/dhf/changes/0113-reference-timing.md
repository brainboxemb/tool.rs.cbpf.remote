# I113 — Separate Desktop reference timing (#294)

## Goal

Explain the measured Windows Desktop verification latency before changing test organization or coverage.

## Scope

Use the existing independent reference reader and actual Desktop fixture. Split each successful or explicitly refused reference request into connection, send, reply wait (including Desktop scheduling/kernel work), JSON decoding and socket cleanup durations. Preserve the existing total duration and command label so prior log analysis still works. Do not expose parameters, replies, tokens or paths. No product transport, timeout, request count, retry or execution changes. This is diagnostic evidence, not a performance improvement.

## Acceptance

- Unit test deterministic timings, exact request count, unchanged reply, explicit refusal and timeout behavior. No credential logging.
- Standard and Secure Engine checks retain their current scope. Compare same-source Windows/Linux timing distributions from the actual fixture; distinguish the client's reply wait from kernel-only timing.
- Keep all geometry, identity and scope observations. Do not add a framework or dependencies. No MAIN promotion.
