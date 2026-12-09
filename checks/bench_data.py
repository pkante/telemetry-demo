#!/usr/bin/env python3
"""Builds the cost & performance benchmark input: the shared test data repeated many times.

Each copy gets unique event IDs and timestamps shifted by one week, so duplicates, late events
and broken lines keep their original proportions and every copy lands in its own time windows.
Deterministic, so legacy and new jobs are measured on byte-identical input.

Usage: python3 checks/bench_data.py      (prints the path; reuses the file if it exists)
"""
import json

from common import EVENTS, OUT_DIR

COPIES = 200
SHIFT_MS = 7 * 24 * 60 * 60 * 1000
BENCH_EVENTS = OUT_DIR / "bench" / f"events-x{COPIES}.jsonl"


def shifted(line, copy):
    try:
        event = json.loads(line)
    except ValueError:
        return line
    if not isinstance(event, dict):
        return line
    if isinstance(event.get("event_id"), str):
        event["event_id"] = f"{event['event_id']}-c{copy}"
    for field in ("event_ts", "ingest_ts"):
        if isinstance(event.get(field), int) and not isinstance(event.get(field), bool):
            event[field] += copy * SHIFT_MS
    return json.dumps(event, separators=(",", ":"))


def build():
    if BENCH_EVENTS.exists():
        return BENCH_EVENTS
    lines = EVENTS.read_text().split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    BENCH_EVENTS.parent.mkdir(parents=True, exist_ok=True)
    tmp = BENCH_EVENTS.with_suffix(".tmp")
    with open(tmp, "w") as out:
        for copy in range(COPIES):
            for line in lines:
                out.write(shifted(line, copy) + "\n")
    tmp.rename(BENCH_EVENTS)
    return BENCH_EVENTS


def count_lines(path):
    with open(path, "rb") as f:
        return sum(1 for _ in f)


if __name__ == "__main__":
    print(build())
