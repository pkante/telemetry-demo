# Legacy jobs (Scala 2.12 + Spark 3.5 Structured Streaming)

These are the jobs being retired. Each job is a pure `transform` over parsed events
(`jobs/*.scala`); `StreamingMain` wires a job to Kafka in production.

`ReplayRunner` replays a captured events file through the jobs in Spark local mode. It is the
source of truth for `test-data/expected/`:

```bash
cd old-jobs
sbt "runMain com.demo.telemetry.ReplayRunner all ../test-data/events.jsonl ../test-data/expected"
```

Requires JDK 17 and sbt. CI does not run these jobs; it compares the Rust jobs against the
recorded expected results.
