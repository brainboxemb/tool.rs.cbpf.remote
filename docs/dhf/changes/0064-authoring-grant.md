# I064 — Restore negotiated Assistant authoring role and MCP grant (#180)

## Goal

Restore the former Remote's capability-negotiated authoring context instead of asking the user to paste API documentation.

## Change

Adapt the old `assistant/grant.rs` and session/new HTTP capability negotiation. An explicit trusted host grant identifies a numeric IPv4 loopback endpoint and 64-character hexadecimal bearer. No arbitrary URL, file, terminal, CAD or Run access. The granted role explains api_index, api_lookup, model_list/read/create/update/validate and correction of exact revisions. It does not claim CAD execution or inspection is available. If validation is unavailable, report it. Ordinary chat retains its existing no-grant role.

Require the agent's exact advertised HTTP MCP capability before creating a granted session. Use the already supported systemPrompt append, or separate role block on the first real prompt. Do not silently downgrade an explicitly requested grant. Never render echoed credentials. Disconnect/failure invalidates the session.

## Verification

- Exact old wire shape, role and fallback; no grant in ordinary chat; unsupported capability, invalid token/port and token echo refused.
- No filesystem/terminal client methods or autonomous Run. Existing protocol tests retained.
- Both platforms. Initial test-only negotiation; no new listener, dependency, provider launch or product grant. Actual previous MCP SDK and owner dispatch remain the reference for later integration.

## Status

Implementation and qualification pending.
