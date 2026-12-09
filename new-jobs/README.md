# Rust stream processors

| Path | What |
|---|---|
| `crates/telemetry-core` | Shared parsing, dedup, late cutoff, location rounding, `Job` trait, replay runtime |
| `jobs/charging-sessions` | Reference migration |
| `deploy/` | Dockerfile (one image per job) and Kubernetes manifests |

Run a job on the shared test data:

```bash
cargo run --release -p charging-sessions -- --input ../test-data/events.jsonl --output -
```

## How the guarantees map

| Guarantee | Legacy Spark | Rust |
|---|---|---|
| Exactly-once results | `dropDuplicates("event_id")` + checkpointed offsets | `Dedup` on `event_id`; Kafka read-committed + transactional output in the platform runtime |
| Ordering | Aggregations by event time | Aggregations by event time; results never depend on arrival order (tested per job) |
| Late events | Dropped after 10 min (except OTA status) | Same, via `is_on_time` |
| Location privacy | `Privacy.coarse` | `CoarseLocation` |
