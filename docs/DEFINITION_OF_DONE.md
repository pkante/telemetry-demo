# Definition of done

A migrated job can merge only when every row is satisfied.

| # | Requirement | Enforced by |
|---|---|---|
| 1 | Builds | CI: **Build** |
| 2 | Formatter and linter pass with no warnings | CI: **Coding standards** (`cargo fmt --check`, `cargo clippy -- -D warnings`) |
| 3 | All tests pass | CI: **Tests** |
| 4 | Job has its own tests for duplicates, late events and broken lines, expected results and a k8s manifest | CI: **Tests** (`checks/job_inventory.py`) |
| 5 | Results match the legacy job on the shared test data | CI: **Results match** (`checks/compare_results.py`) |
| 6 | No exact locations in the output | CI: **Privacy** (`checks/privacy_scan.py`) |
| 7 | At most half the legacy job's compute cost, and no more memory or processing time, on the same benchmark | CI: **Cost & performance** (`checks/cost_performance.py`) |
| 8 | Guardrail files unchanged | CI: **Protected files** (`checks/protected_paths.py`) |
| 9 | Automated code review findings addressed | Devin Review |
| 10 | A code owner approves | Branch protection + `CODEOWNERS` |

Because rules 4-8 are checked mechanically on every PR against the same shared helpers, a
new job that passes them does not need its own privacy review.
