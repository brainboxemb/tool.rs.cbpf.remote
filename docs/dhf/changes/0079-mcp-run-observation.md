# I079 — Read Run and Apply observations through local MCP (#211)

## Goal
Verify the existing local MCP read tools against actual completed model results, not just against a disconnected workbench. Keep the existing restricted seven-tool grant. Run and Apply remain locally initiated through the shared workbench dispatcher.

## Scope
Extend the existing GUI parameter workflow (I031/I078) with two bounded read-only HTTP checks: after the second Apply and after the next Run. Reuse the I075 HTTP peer and explicit grant lifecycle; compare the exact retained observation, geometry and Communication rows with the owner before and after each read. Use the same executable and desktop. No additional application mode, dependency, execution route, file access or model authority. Verify that both model_run and parameters_apply remain refused. Revoke the grant after each observation. The peer must not receive expected geometry or access the CAD connection.

## Acceptance
- Actual local MCP initialize/list/call after each completed action. Obtain parameters_list, run_result and communication_list through HTTP. Verify the exact owner observation, distinct generated document IDs, all five parameters and expected volumes 68000 (Apply) and 56980 mm³ (Run) using the existing independent SolidCraft verification. No extra CAD traffic or changed editor binding; both source tabs remain intact.
- Refuse ungranted model Run and Apply, revoke the listener, retain no credentials in evidence. Existing I075 connection/refusal tests remain unchanged.
- Add MCP-002 to the executable report, with negative report test for missing or inconsistent retained observations. Both Linux and Windows; no release or new source admission.
