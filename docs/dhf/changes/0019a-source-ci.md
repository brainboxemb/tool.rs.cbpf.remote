# I019a — Source tooling and focused qualification (#50)

## Goal

Remove avoidable setup and unrelated CAD/performance checks from ordinary CI. This step is independent of the Docker image publication in I019.

## Design

Run the three existing Python modules directly from source via PYTHONPATH and install only pinned PyYAML on hosted runners. Keep pyproject package declarations for distribution; source test checks names, dependencies and import provenance directly. Do not build and install internal wheels for normal execution. No new Python entrypoint or build framework.

Keep existing changed-path policy, with explicit tooling rules: test-only changes run module tests only, verifier implementation changes select their owned verification tasks, CI policy and shared build infrastructure changes select conservative product scope on both platforms. Do not include performance in automatic shared changes; explicit selection, stable promotion and manual full verification still include it. Unknown paths retain safe product scope. Production native connection/transport/model execution paths select real control where behavior may change; changes to editor input and actual Run path retain existing GUI and geometry verification. Layout-only source may be separated later. No changes to actual geometry acceptance or product logic. New image recipe path selects build/test, not the CAD fixture.

Run ordinary module tests once in the selected runner, never build Python wheels. PR and DEV policy remains until a separate exact-tree evidence reuse design. Full workflow change is qualified both OS, including current real GUI/CAD regressions. Confirm subsequent focused scope via tests and actual selected run, not by comparing a cold build to a warm build.

## Acceptance

Source imports and declared dependency contract pass; actual Python test suites and current full product checks pass. Resolver tests distinguish ordinary app, transport test, GUI, native CAD and tooling test-only changes, and ensure manual/stable full verification. Record setup and actual job time separately. No promise of sub-10-second hosted job before Docker transfer and runner overhead are measured.
