# Work reports

Write a report after every work session. A report records results, not intended work. Name it `I001-01.md` (integration ID and session number). The last report for an integration is written after merge and includes the dev build.

| Report | Status |
| --- | --- |
| [I001-01](I001-01.md) | Initial implementation and PR build |
| [I001-02](I001-02.md) | Merged into dev; Linux and Windows passed |
| [I002-01](I002-01.md) | Desktop window merged; both platforms passed |
| [I002-02](I002-02.md) | CI cleanup, merged and verified |
| [I002-03](I002-03.md) | Module-based CI and branch selection, merged and verified |
| [I003-01](I003-01.md) | Direct SolidCraft connection, merged and verified |
| [I004-00](I004-00.md) | Initial implementation session, reconstructed after review |
| [I004-01](I004-01.md) | First CAD model, PR qualification and merge; see I004-02 for DEV result |
| [I004-02](I004-02.md) | DEV qualification result |
| [I004-03](I004-03.md) | Final evidence and review corrections; I004 acceptance passed |
| [I005-01](I005-01.md) | Architecture design and I004 document review |
| [I005-02](I005-02.md) | Design merged; DEV passed |
| [I006-01](I006-01.md) | Implementation, PR evidence and premature-stop deviation |
| [I006-02](I006-02.md) | DEV and documentation-only verification passed |
| [I007-01](I007-01.md) | Worker implementation, PR verification and merge |
| [I007-02](I007-02.md) | DEV verification passed |
| [I008-01](I008-01.md) | Tooling migration PR and merge |
| [I008-02](I008-02.md) | DEV, docs-only and focused verification passed |
| [I009-01](I009-01.md) | GUI CAD worker and diagnostics; final PR and DEV passed |
| [I010-01](I010-01.md) | Python execution investigation preparation; implementation pending |
| [I010-02](I010-02.md) | Python reference, Runtime decision and DEV acceptance |
| [I011-01](I011-01.md) | Isolated Runtime consumer compiled; guest execution pending |
| [I011-02](I011-02.md) | Reconstructed previous consumer preparation and session deviation |
| [I011-03](I011-03.md) | Actual CBPF geometry on both platforms; merged, DEV pending |
| [I011-04](I011-04.md) | Final DEV acceptance passed on both platforms |
| [I012-01](I012-01.md) | Minimal editor focused verification passed; final test package pending |
| [I012-02](I012-02.md) | Dated review correction and automated acceptance evidence |
| [I012a-01](I012a-01.md) | Single build and independent crates; first cache run |

| [I012a-02](I012a-02.md) | Measured dev profile, cache-key correction and final acceptance status |

## Report format

Preserve previous reports. Add dated corrections with the evidence that changed. Keep the summary to five lines; use plain engineering English.

| Section | Required content |
| --- | --- |
| Summary | Result, integration status, blocker and next action |
| Session | Requested duration, UTC start/end or known bounds, active time or unknown, shortfall/overrun if known |
| Work completed | Change, issue, PR, actual changes |
| Tests | Commands or reference, platform, pass/fail/skip, scope |
| Performance | Comparable scope, cache state, compilation total, test and job duration; explicit missing measurements |
| Failures and corrections | Failed, cancelled, retried and untested checks; no invented causes |
| Integration | Tested checkout, PR/merge/DEV evidence or pending |
| Next action | Concrete remaining work |
| References | Exact commands, commits, CI links, artifact identities where relevant |

### Timing names

Use the same labels as CI. Historical names are retained in historical reports, not reused as vague headings.

| CI label | Definition |
| --- | --- |
| Application build (empty target / existing target) | Application Cargo build; target directory absent/present, not proof of cache hit |
| Rust tests (including harness build) | Cargo test elapsed, includes test-harness compilation |
| Runtime consumer build (historical) | Second Cargo build with Runtime feature and model profile; include in total compilation |
| Runtime product tests (historical) | Cargo test with Runtime feature |
| Runtime consumer execution | Process loading guest and running reference models against a stub |
| Warm unchanged / GUI source-edit / Restored-source build | Explicit performance experiment with same selected Cargo command; records compiled/fresh package names |
| Module tests | Sum of three Python unittest commands |
| Setup | First runner-version log to invocation of the CI module |
| Artifact upload | Upload step start to artifact finalization |
| Job span | First runner-version log to final job log; excludes queue, includes setup and upload |

Report cache restore/save separately when measured. Do not add a nested fixture duration to its constituent steps. Compare like scope/platform/profile/cache. Single samples are observations, not proof of speedup. Report total compilation time across distinct build commands; do not hide duplicate work. Use explicit skipped/not measured entries. Update these definitions together with changed CI labels.
