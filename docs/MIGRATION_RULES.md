# Migration rules

These rules apply to every Scala/Spark to Rust job migration. They are also loaded into
Devin as Knowledge, so every session follows them.

1. **Follow the reference job.** Match the structure and style of the already-migrated
   `new-jobs/jobs/charging-sessions/`: a `lib.rs` with the job, a three-line `main.rs`,
   integration tests in `tests/`, and a manifest in `new-jobs/deploy/k8s/`. Reuse
   `telemetry-core` instead of re-implementing parsing, dedup, the late cutoff or rounding.
2. **Results must match exactly.** A migrated job must produce the same results as the legacy
   job on `test-data/events.jsonl`, including how it treats duplicates, late events and broken
   lines. Read the legacy job: not every job treats late events the same way.
3. **Never change the guardrails.** Do not edit `test-data/`, `checks/`, `old-jobs/`, this file,
   `docs/DEFINITION_OF_DONE.md`, `.github/`, `CODEOWNERS` or `AGENTS.md`. If a check looks
   wrong, stop and explain why in the PR instead of changing it.
4. **Never output exact locations.** Location tied to a VIN is personal data. Every emitted
   coordinate goes through `telemetry_core::CoarseLocation` (0.01 degree grid). No new
   location fields, and never log raw events.
5. **No warnings, and tests for every job.** `cargo fmt --check` and
   `cargo clippy -- -D warnings` must pass. Every job has its own tests, including tests named
   for duplicates, late events and broken lines.
6. **Done means green and documented.** A job is done only when every CI check passes and its
   PR includes a summary and the check-results table from the PR template.
