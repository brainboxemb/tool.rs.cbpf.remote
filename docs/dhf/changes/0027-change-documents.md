# I027 — Clear change documents (#77)

## 1. Purpose

Make every change document easy to read and review. A change document explains why a change is needed, what changes, how to verify it and which decisions are still open.

## 2. Change and requirements

- Rewrite the 30 existing numbered change documents in plain English.
- Use the same four headings: Purpose, Change and requirements, Acceptance criteria, and Status and verification history. Add a table only where it helps explain a contract or test.
- Keep requirements, implementation choices and results separate. A successful CI run does not mean the maintainer approved the design.
- Keep historical documents and reports traceable. Link each rewritten document to its original version at commit `416bd4112a59110ec0bb2188862a0e57a2ab1abf`. Do not change the recorded test results.
- Mark withdrawn decisions clearly. In particular, the maintainer rejected the separate worker executable, runtime directory and ZIP delivery described in I023 on 9 December 2026. The product must be one `cbpf-remote.exe`. I026 (#76) is not implemented or qualified by this documentation change.
- Do not change product code, build settings or the execution architecture. Do not select a new technical mechanism without a separate design.

## 3. Acceptance criteria

1. Every existing numbered change document is rewritten and listed in the index.
2. Each document explains its purpose, concrete scope, verifiable acceptance criteria and decision status. The historical criteria are not represented as newly approved requirements.
3. Each original document is available at the linked immutable commit. Existing work reports remain unchanged.
4. I023 clearly separates the RustPython requirement, the historical implementation and the rejected delivery design.
5. The change contains documentation only. Review the diff before integration.

## 4. Status and verification history

Requested by the maintainer on 9 December 2026. The rewritten documents are a review candidate, not approval of any open architecture decision. See [issue #76](https://github.com/brainboxemb/tool.rs.cbpf.remote/issues/76) for the single-executable requirement.
