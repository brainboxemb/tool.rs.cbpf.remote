# I045 — Source provenance and execution admission (#139)

## Goal

Prevent source of agent or unknown origin from entering the transitional native interpreter. This is a prerequisite for the mandatory sandbox in [I043](0043-sandbox-document-interface.md), not a substitute for it. Preserve the existing single executable and shared document owner from I044.

## Proposed design

A source revision establishes identity, not trust. Separate source origin from execution admission. An origin recorded by the trusted application must not be a caller-supplied permission.

- Begin with two restrictive classifications: Unknown (including ordinary imported files without independently established provenance) and Agent. Neither allows native execution. A separately established trusted-local policy, if retained temporarily, requires its own explicit design and evidence; do not infer it from approval, file location, local edits, or a CLI option.
- Record accepted Assistant replacement in the document owner, including a replacement identical to existing text. Changing the origin invalidates earlier captures even when text is unchanged. Keep restrictive origin across edits, Undo/Redo, discard, save and path changes. On reopening without independently valid provenance, classify as Unknown, never as native-trusted. Exact persisted agent-origin audit metadata is a further design item; Unknown preserves the restrictive execution decision but does not prove the original origin.
- Carry source origin with the immutable source snapshot and eventual execution input. Do not copy document state or elevate origin in the GUI. A failed or stale approval must leave text and origin unchanged.
- Enforce admission in the shared model execution owner before native execution or CAD traffic, including parameter pre-reads in Apply. Read the exact file bytes once, validate and execute only that snapshot. Include CLI and internal child entrypoints in the review. No native fallback if isolated execution is missing or fails.
- Keep fixed benign native verification separate from product permission. Existing native qualification does not prove arbitrary source isolation. Do not add a generic native-trust switch just to preserve old tests. Integrate the admission boundary with an explicitly reviewed transition for human modeling; do not silently ship a workbench that cannot run ordinary models.
- The external ACP process requires separate OS or provider containment. Application source admission cannot prevent an unrestricted process from using its own OS capabilities.

## Verification specification

| ID | Input / precondition | Expected result |
| --- | --- | --- |
| V01 | Accept changed or identical agent replacement on current capture; stale attempt | Agent origin, new revision if state changes, old capture invalid; stale attempt no mutation. |
| V02 | Agent source edited, Undo/Redo, discarded, saved under another name; switch tabs | Restrictive origin retained for that document; no cross-tab change. |
| V03 | Reload source with no or invalid provenance | Unknown, no native trust; exact persisted origin mechanism remains to be established. |
| V04 | Agent or unknown input to Run, Apply and CLI with no sandbox | Deny before interpreter or CAD traffic; no mutation. |
| V05 | Missing guest, failed sandbox, or malformed admission | No native fallback; bounded diagnostic. |
| V06 | Fixed benign native verification, human model migration, real SolidCraft | Explicit separate test policy and evidence; existing document preserved; no permission inferred from a fixture. |
| V07 | Linux and Windows qualification | Actual build/tests and relevant desktop evidence; no claim of external-agent or WASM isolation from admission alone. |

## Staging and status

Stage A records restrictive in-session origin on exact source captures, with tests. Stage B establishes the actual shared admission boundary and reviewed human-model migration. The branch is not ready to integrate until the required behavior is qualified; origin tracking alone does not enforce isolation. No new authority, dependency, or trust prompt is introduced in stage A.

## Integration split — 2026-12-11

Stage A passed the focused Linux and Windows checks. It may be integrated independently to unblock restoration of the existing scoped authoring tools, while external Assistant launch and proposal approval remain refused. This changes neither native admission nor CAD authority. Stage B is tracked separately in [#173](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/173); the parent I045 acceptance remains incomplete. Do not expose agent source creation or execution in the delivered product before the applicable boundaries are qualified.
