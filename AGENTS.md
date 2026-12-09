# Agent instructions

This repo migrates vehicle telemetry jobs from Scala/Spark (`old-jobs/`) to Rust (`new-jobs/`).

- Read `docs/MIGRATION_RULES.md` before changing anything. The rules are not optional.
- The reference migration is `new-jobs/jobs/charging-sessions/`. Copy its shape.
- Run every merge check locally with `checks/run_all.sh` (needs Rust and Python 3).
  `python3 checks/compare_results.py <job_name>` shows exactly which rows differ.
- Never edit `test-data/`, `checks/`, `old-jobs/`, `docs/MIGRATION_RULES.md`,
  `docs/DEFINITION_OF_DONE.md`, `.github/`, `CODEOWNERS` or this file.
- New jobs must be registered by name in `checks/jobs.json`; that file is protected, and every
  remaining job is already registered.
- Open one PR per job using `.github/pull_request_template.md`.
