# Development rules

- One repository, one Cargo workspace, one lockfile. Start with ordinary modules; add dependencies only for demonstrated requirements.
- Small integrations: numbered change first, implementation, targeted verification, PR into dev, then a completed integration report. Promote to main at qualified checkpoints. No extra CI framework, custom cache or Docker image without measured need.
- Each change in docs/changes records goal, scope, acceptance criteria, exact commands and decisions. After merge record exact integration commit, CI run, failures, retries and build measurements in docs/log.md. Never claim unrun checks passed.
- Measure cold build, warm build, changed-source build where relevant, tests, setup, artifact publication and total CI time separately. Target a usable warm development executable within five minutes. Preserve meaningful verification.
- Use standard Cargo with --locked. Keep CI thin. Add dependency caching only when measurements justify it.
- Record each requested work session, budget, UTC observations, measured active elapsed or unknown, outcomes, failures and next action. No invented elapsed times or background work.
