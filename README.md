# telemetry-demo

A small mock of a vehicle telemetry pipeline mid-migration from Scala/Spark Streaming to Rust
stream processors on Kubernetes. No real code or data: fake VINs, locations and events.

| Job | What it does | Legacy (`old-jobs/`) | Rust (`new-jobs/jobs/`) |
|---|---|---|---|
| Charging sessions | Totals energy and time per charging session per car | yes | **migrated** |
| Battery health | 5-minute average battery readings per car; flags unhealthy batteries | yes | not yet |
| OTA status | Latest software update status per car and campaign | yes | not yet |
| Diagnostics alerts | Flags cars reporting critical trouble codes | yes | not yet |
| Cabin climate | Hourly cabin climate (HVAC) use per car; flags high climate load that drains range | yes | not yet |

## Layout

| Path | What |
|---|---|
| `old-jobs/` | Legacy Scala 2.12 / Spark 3.5 jobs (Kafka streaming entry point + local replay) |
| `new-jobs/` | Rust workspace, Dockerfile and k8s manifests |
| `test-data/` | Synthetic events and the legacy jobs' expected results |
| `checks/` | Results match, privacy, cost & performance, job inventory and protected-files checks |
| `docs/` | Migration rules and definition of done |

## Guardrails

Every PR runs **Build**, **Coding standards**, **Tests**, **Results match**, **Privacy**,
**Cost & performance** and **Protected files** in CI. Cost & performance replays a 1.1M-event
benchmark through the new job and fails unless it costs at most half of the legacy Spark job
(recorded in `checks/perf_baseline.json`) and uses no more memory or time. Merging also needs a code owner's approval. See
[docs/DEFINITION_OF_DONE.md](docs/DEFINITION_OF_DONE.md) and
[docs/MIGRATION_RULES.md](docs/MIGRATION_RULES.md).

```bash
checks/run_all.sh                                   # all checks locally
python3 checks/compare_results.py battery_health    # one job, row-level diff
python3 checks/cost_performance.py battery_health   # one job, legacy vs new cost and speed
```
