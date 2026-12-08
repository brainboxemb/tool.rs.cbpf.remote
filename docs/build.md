# Build and performance

Use standard Cargo with the committed lockfile. Debug builds are the development baseline.

| I001 metric | Linux | Windows |
| --- | --- | --- |
| Setup | Pending | Pending |
| Cold build | Pending | Pending |
| Warm unchanged build | Pending | Pending |
| Tests | Pending | Pending |
| Executable smoke | Pending | Pending |
| Artifact upload | Pending | Pending |
| Total job wall time | Pending | Pending |

First CI run deliberately starts without a project target cache. The immediate second build uses the same runner target directory. This is not a measured source-edit rebuild or cross-run cache hit. Cargo timing HTML and measured command durations accompany the binary. Job timestamps account for setup and upload. Five minutes is a target, not a result.
