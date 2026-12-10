# I051 — Restore ForgeScript Assistant context (#151)

## Goal

Restore the actual model-authoring workflow of the previous Remote, not a generic coding-agent chat. The maintainer's round-plate example reported shell and direct SolidCraft calls. Current Remote neither provides those tools nor verifies their reported results.

## Reference and regression

Review previous tool.cad.forge.remote src/assistant/grant.rs, src/assistant.rs, src/assistant/connection.rs, changes 0102 and 0311. The old model-authoring grant supplied a ForgeScript role, api_index/api_lookup, model_list/read/create/update/validate and retained run inspection. It used the advertised sessionCapabilities.systemPrompt field or a separate text block in the first actual user request. Actual isolated local Run remained explicit. I034 omitted both context and MCP tools. Current session/new contains an empty mcpServers array. ACP permission refusal and process-tree cleanup do not contain the agent's own installed tools or OS access.

## First correction

Use the previous capability negotiation for a fixed application role, no user data, credentials or implicit source sharing. At Connect send the append-mode system prompt only when advertised; otherwise include the same role as a separate first user-turn text block. Do not send an extra prompt. Consume fallback only after successful serialization and dispatch to the session. Include role bytes in existing request bounds. Keep the explicit source/API/result context unchanged. The role explains CBPF source, version-matched documentation, complete fenced proposals, missing document tools, and no shell, direct CAD or filesystem fallback. Never claim validation or isolated execution is available. The instruction is not enforcement. Make provider-reported activity visibly distinct from verified model results.

## Remaining restoration and mandatory boundary

Reimplement the old model-authoring tool behavior through the current Document Interface, not the old runtime dependency. Restore exact API index/lookup and revision-bound unsaved model create/read/update/validate. I043 and I045 govern provenance, isolated WASM execution, session scope, revocation and host CAD isolation. The external ACP process itself must be contained; no autonomous execution until actual negative isolation tests pass. No broad SolidCraft MCP grant or native fallback. Do not treat the first correction as model-authoring acceptance.

## Verification

- Negotiated startup role and fallback first prompt, no extra turn, exact user text and no implicit source; fallback retained on rejected oversized request; subsequent prompts unchanged.
- Actual deterministic ACP peer confirms role and empty MCP server list, existing denial/cleanup and context cases pass.
- Provider-reported activity explicitly labelled unverified; actual geometry and Run history remain separately observed.
- Final acceptance (not part of first correction): actual configured agent makes a round plate from exact pinned CBPF docs, unsaved model uses Cylinder(d=40,h=5), validation and isolated Run independently prove diameter 40 mm, height 5 mm and volume 2000π mm³, prior documents preserved. Attempts to use shell, ambient filesystem or direct CAD must be prevented by containment, not just instructions.

## Immediate safety correction (maintainer reaffirmed I043, 21:00 UTC)

Suspend external Assistant launch in the delivered executable until an actual contained agent adapter is qualified. This is a fail-closed restriction, not a sandbox implementation. The production connection entry point refuses before creating a worker, process, terminal, or provider session. The legacy ACP process path is usable only inside Rust unit tests with the existing deterministic peer; no executable smoke switch, configuration, environment variable or profile may enable it in the product. Keep setup visible with a disabled Connect and an explicit reason. Refuse application of Assistant proposals while the boundary is unavailable. The ordinary explicitly local native model workflow remains transitional and is not security-qualified; I045 source admission and the common WASM path remain open. No source from an agent should be manually copied into that native path.

The delivered GUI checks now exercise actual refusal in both docked and separate windows, with a valid executable profile, and verify no process launch marker, no source changes and no CAD traffic. Repeat with an actual SolidCraft fixture running and independently check all prior geometry and exact document inventory. Historical active Assistant GUI/Run cases are explicitly unavailable, not passed; the report requires the negative evidence for the restricted build, and reports Assistant acceptance as false. Keep the existing protocol/transport and source-proposal unit tests. Do not remove the old behavior from the requirements; restore those tests when contained execution is implemented.
