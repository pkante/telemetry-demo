#!/usr/bin/env python3
"""Measures the legacy Spark jobs on the benchmark input and records checks/perf_baseline.json.

Run by a code owner when the legacy jobs or the benchmark change (needs JDK 17 and sbt):
    python3 checks/measure_legacy_baseline.py

Each job runs in its own Spark local[4] JVM, the same way test-data/expected/ is produced.
A run on a 100-event file measures JVM and Spark startup, which is subtracted from the
benchmark run so the baseline counts only steady-state processing (the fairest case for Spark).
"""
import datetime
import json
import platform
import subprocess

from bench_data import build, count_lines
from common import EVENTS, OUT_DIR, ROOT, all_jobs
from perf_common import BASELINE, measure

OLD_JOBS = ROOT / "old-jobs"
JVM_OPTS = ["-Xmx2g"] + [
    f"--add-opens=java.base/{p}=ALL-UNNAMED"
    for p in ["java.lang", "java.lang.invoke", "java.lang.reflect", "java.io", "java.net", "java.nio",
              "java.util", "java.util.concurrent", "java.util.concurrent.atomic", "sun.nio.ch",
              "sun.nio.cs", "sun.security.action", "sun.util.calendar"]
]


def classpath():
    out = subprocess.run(["sbt", "-batch", "compile", "export Runtime / fullClasspath"],
                         cwd=OLD_JOBS, capture_output=True, text=True, check=True).stdout
    return out.strip().splitlines()[-1]


def main():
    bench = build()
    events = count_lines(bench)
    tiny = OUT_DIR / "bench" / "tiny.jsonl"
    tiny.write_text("\n".join(EVENTS.read_text().splitlines()[:100]) + "\n")
    cp = classpath()

    def run(job, path):
        cmd = ["java", *JVM_OPTS, "-cp", cp, "com.demo.telemetry.ReplayRunner",
               job, str(path), str(OUT_DIR / "bench" / "legacy")]
        return measure(cmd)

    baseline = json.loads(BASELINE.read_text()) if BASELINE.exists() else {}
    jobs = {}
    for job in all_jobs():
        name = job["name"]
        startup = min((run(name, tiny) for _ in range(2)), key=lambda m: m["wall_s"])
        full = min((run(name, bench) for _ in range(2)), key=lambda m: m["wall_s"])
        jobs[name] = {
            "startup_s": round(startup["wall_s"], 2),
            "wall_s": round(full["wall_s"] - startup["wall_s"], 2),
            "cpu_s": round(full["cpu_s"] - startup["cpu_s"], 2),
            "peak_mb": round(full["peak_mb"]),
        }
        print(name, jobs[name])

    baseline.update({
        "measured": datetime.date.today().isoformat(),
        "host": f"{platform.machine()}, {subprocess.run(['nproc'], capture_output=True, text=True).stdout.strip()} vCPU",
        "engine": "Spark 3.5.1 local[4], JVM -Xmx2g",
        "benchmark_events": events,
        "legacy": jobs,
    })
    BASELINE.write_text(json.dumps(baseline, indent=2) + "\n")
    print(f"wrote {BASELINE.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
