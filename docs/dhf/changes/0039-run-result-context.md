# I039 — Explicit retained Run result in Assistant context (#127)

## Goal

Let a user explicitly include one selected completed Run or parameter Apply observation in an Assistant question. The existing Runs panel, source capture, Assistant preview and message limits remain the authority. No automatic sharing, live CAD read, mutation, execution or new agent permission.

## Existing work and design review

I032 retains up to 16 accepted actions with exact local source capture and returned results. I035 sends only explicitly selected source/API context. I037 applies a reviewed source replacement only after local approval. I038 verifies a known reviewed source through the ordinary explicit Run. The previous Remote's Runs panel displays retained observations and its Assistant supports explicit attachments; the proposed result-context attachment is a new extension, not an exact legacy feature.

Use the existing selected record and source capture. Keep the local action ID and path in the workbench, not the transmitted JSON. The new data is a read-only projection of an existing completed result, not a second run log. Do not copy raw trace, document identifiers, token, source file path, unselected record or live CAD state. Diagnostic strings may themselves contain local paths or source text; explicitly warn and show the exact preview before sending. This is not a redaction guarantee.

## Proposed interaction

1. Select the retained result in Runs. Add it to the connected Assistant only when the exact captured tab/path/text still matches the active editor and the record is complete. Pending, stale, closed and evicted records are refused. Do not automatically include source; the existing source selection remains separate.
2. Keep at most one result selection in the draft; an explicit second selection replaces it only if the resulting prompt fits the existing limits. Show selected Run/Apply and allow removal. Recheck record retention and exact editor source before Send. If stale, require removal or a new explicit selection.
3. Include kind and outcome, observed geometry (body count, names, closure, volumes and bounds), recorded parameter name/expression/display value/unit, requested Apply changes where relevant, and the recorded diagnostic. Failed actions must label the CAD outcome uncertain and include no confirmed geometry. If parameters or measurement are unavailable, explicitly mark that field unavailable; never invent zero or a successful result.
4. Compose into the existing exact JSON preview as optional `run_result`. Ordinary chat without context remains byte-identical. Use the existing 16 KiB text / 32 KiB serialized request limits and local rejection before send, not a new transport. Clear result context only on accepted submission, explicit removal or connection reset. No CAD handle is given to the agent.

## Measured design input

Linux I038 PR artifact 16426544223, checkout 4af1f7e14d17c0342130e8bf98a275648bda9aa8. Example compact JSON projection sizes (UTF-8; excludes outer prompt and escaping) from retained representative measurements:

| Example | Raw observation bytes | Proposed projected bytes |
| --- | ---: | ---: |
| Reviewed Box | 558 | 235 |
| Parameter box | 2333 | 808 |
| Sketch plate | 329 | 137 |
| Independent bodies | 2272 | 688 |
| FlexBenchDog | 5504 | 1842 |
| Applied parameter box | 2331 | 810 |

These sample sizes do not prove all models fit; refuse oversize without truncation. Source and API context still count against the same budget.

## Verification specification

| ID | Input / precondition | Expected observation |
| --- | --- | --- |
| V01 | Chat without selected result | Existing payload unchanged. |
| V02 | Completed current Run with measured geometry and parameters | Exact public projection of that selected action; no local IDs/path/trace. |
| V03 | Completed Apply | Requested changes identified as requested; confirmed observation separately retained. |
| V04 | Failed action, parameter observation unavailable or measurement unavailable | Explicit uncertain/unavailable state; never invented geometry or confirmed inputs. |
| V05 | Pending, wrong tab, changed source, save-as, closed or evicted record | Refused before sending; no replacement with another record. |
| V06 | Selected result plus source/API context; Unicode or oversized diagnostic | Exact preview and independently verified decoded message; bound enforced, no truncation. |
| V07 | Rejected or accepted prompt, remove result, disconnect | Existing draft and acknowledgement semantics; no implicit sharing. |
| V08 | All result context actions | Editor text, source file, Run history, CAD trace and document inventory unchanged. |

First independent checkpoint is the projection and local identity/retention helper with unit tests. Do not change the running I038 candidate. Integrate with qualified I038 before adding the GUI/peer checks. Actual provider and physical interaction remain manual.

## Status

Proposed product extension, implementation choices above are not an execution-authority decision. No new dependency or protocol.

## Implementation checkpoint

I038 PR #126 passed both platforms and was merged at 434509bb9b9e2d5deb17b65873cae65c2f9d55d7. The independent I039 helper run 48591412404 passed Linux (109 application tests, including all four result projection and identity tests). Integrate the existing Runs selection and Assistant draft; the connected actual CAD check remains unchanged. The result selection is deliberately separate from source selection and never creates source-proposal authority by itself.

The GUI selects the existing retained record and passes a read-only history reference to the Assistant draft for exact source/retention validation. Geometry uses explicit available/unknown fields and only the documented measurement projection. Parameter display values remain strings from the existing observation. The disconnected synthetic peer verifies the exact selected failed result (including Unicode) without including the pending or other retained record, source, paths or CAD data. The real I038 connected geometry scenario remains separate. Unit tests cover the success projection and unavailable observations. No new dependency or protocol.

## Integration

PR #128 passed after a same-revision Linux environment retry. Permanent DEV passed both platforms. See [I039-01](../reports/I039-01.md). The successful projection is unit tested; the peer fixture covers a synthetic failure. I041 extends the real geometry feedback evidence. Manual provider acceptance remains separate.
