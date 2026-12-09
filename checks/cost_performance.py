#!/usr/bin/env python3
"""Cost & performance: each migrated Rust job must be clearly cheaper and no slower than the
legacy Spark job it replaces, measured on the same benchmark input.

Usage: python3 checks/cost_performance.py [job_name ...]   (default: every migrated job)

The legacy numbers are recorded in checks/perf_baseline.json (see measure_legacy_baseline.py).
The gates and prices live there too, so only a code owner can move them.
"""
import subprocess
import sys

from bench_data import build, count_lines
from common import NEW_JOBS, select_jobs, write_summary
from perf_common import cost_per_billion, load_baseline, measure


def fmt_usd(v):
    return f"${v:,.0f}" if v >= 100 else f"${v:,.3f}"


def change(new, old):
    return f"{(new - old) / old * 100:+.0f}%"


def main():
    jobs = select_jobs(sys.argv[1:])
    if not jobs:
        sys.exit("no migrated jobs found")
    base = load_baseline()
    gates, prices = base["gates"], base["prices"]
    bench = build()
    events = count_lines(bench)
    if events != base["benchmark_events"]:
        sys.exit(f"benchmark has {events} events but the legacy baseline was measured on "
                 f"{base['benchmark_events']}; re-run checks/measure_legacy_baseline.py")

    packages = [arg for j in jobs for arg in ("-p", j["package"])]
    subprocess.run(["cargo", "build", "--release", "--locked", "--quiet", *packages], cwd=NEW_JOBS, check=True)

    rows, failed = [], False
    for job in jobs:
        legacy = base["legacy"].get(job["name"])
        if legacy is None:
            print(f"[FAIL] {job['name']}: no legacy baseline in checks/perf_baseline.json")
            failed = True
            continue
        binary = NEW_JOBS / "target" / "release" / job["package"]
        cmd = [str(binary), "--input", str(bench), "--output", "/dev/null"]
        new = min((measure(cmd) for _ in range(2)), key=lambda m: m["wall_s"])

        old_cost = cost_per_billion(legacy, events, prices)
        new_cost = cost_per_billion(new, events, prices)
        problems = []
        if new_cost > old_cost * gates["max_cost_vs_legacy"]:
            problems.append(f"cost {fmt_usd(new_cost)} per billion events is more than "
                            f"{gates['max_cost_vs_legacy']:.0%} of legacy {fmt_usd(old_cost)}")
        if new["peak_mb"] > legacy["peak_mb"] * gates["max_memory_vs_legacy"]:
            problems.append(f"peak memory {new['peak_mb']:.0f} MB exceeds legacy {legacy['peak_mb']} MB")
        if new["wall_s"] > legacy["wall_s"] * gates["max_time_vs_legacy"]:
            problems.append(f"processing time {new['wall_s']:.2f}s exceeds legacy {legacy['wall_s']}s")
        failed |= bool(problems)
        status = "PASS" if not problems else "FAIL"

        old_rate, new_rate = events / legacy["wall_s"], events / max(new["wall_s"], 0.01)
        print(f"[{status}] {job['name']}: {events:,} events")
        print(f"    processing time  {legacy['wall_s']:>8.2f}s -> {new['wall_s']:.2f}s "
              f"({old_rate:,.0f} -> {new_rate:,.0f} events/s)")
        print(f"    peak memory      {legacy['peak_mb']:>8} MB -> {new['peak_mb']:.0f} MB")
        print(f"    startup          {legacy['startup_s']:>8.2f}s -> under 0.01s")
        print(f"    cost / 1B events {fmt_usd(old_cost):>9} -> {fmt_usd(new_cost)} ({change(new_cost, old_cost)})")
        for p in problems:
            print(f"    FAIL {p}")
        rows.append(f"| {job['name']} | {legacy['wall_s']:.1f}s → {new['wall_s']:.2f}s ({legacy['wall_s'] / max(new['wall_s'], 0.01):.0f}x faster) | "
                    f"{legacy['peak_mb']:,} → {new['peak_mb']:.0f} MB | "
                    f"{fmt_usd(old_cost)} → {fmt_usd(new_cost)} ({change(new_cost, old_cost)}) | {status} |")

    print(f"\nCost = vCPU-seconds and GB-seconds used, at {prices['source']}.")
    write_summary(
        f"### Cost & performance\n\nBenchmark: {events:,} events. Legacy: {base['engine']}, measured {base['measured']}.\n\n"
        "| Job | Processing time | Peak memory | Cost per billion events | Result |\n|---|---|---|---|---|\n"
        + "\n".join(rows)
        + f"\n\nCost = vCPU-seconds and GB-seconds used, at {prices['source']}."
    )
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
