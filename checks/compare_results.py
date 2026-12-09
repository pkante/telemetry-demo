#!/usr/bin/env python3
"""Results match: each migrated Rust job must reproduce the legacy job's expected results.

Usage: python3 checks/compare_results.py [job_name ...]   (default: every migrated job)

Rows are matched on the job's key columns. Every field must be present on both sides with an
equal value; floating point values may differ only by summation-order noise (1e-9 relative).
"""
import math
import sys

from common import ROOT, read_json_lines, run_job, select_jobs, write_summary

REL_TOL = 1e-9
MAX_REPORTED = 15


def equal(a, b):
    if isinstance(a, bool) or isinstance(b, bool):
        return a is b
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return math.isclose(a, b, rel_tol=REL_TOL, abs_tol=1e-9)
    return a == b


def compare(job):
    expected_path = ROOT / "test-data" / "expected" / f"{job['name']}.jsonl"
    if not expected_path.exists():
        return [f"missing expected results {expected_path.relative_to(ROOT)}"], 0, 0
    expected = read_json_lines(expected_path)
    actual = read_json_lines(run_job(job))
    key = lambda row: tuple(row.get(k) for k in job["keys"])
    exp_by_key, act_by_key = {key(r): r for r in expected}, {key(r): r for r in actual}

    problems = []
    if len(act_by_key) != len(actual):
        problems.append(f"output has duplicate keys ({len(actual) - len(act_by_key)} extra rows)")
    for k in sorted(exp_by_key.keys() - act_by_key.keys(), key=str):
        problems.append(f"missing row {k}")
    for k in sorted(act_by_key.keys() - exp_by_key.keys(), key=str):
        problems.append(f"unexpected row {k}")
    for k in sorted(exp_by_key.keys() & act_by_key.keys(), key=str):
        e, a = exp_by_key[k], act_by_key[k]
        for field in sorted(e.keys() | a.keys()):
            if field not in a:
                problems.append(f"{k}: field '{field}' missing")
            elif field not in e:
                problems.append(f"{k}: unexpected field '{field}'")
            elif not equal(e[field], a[field]):
                problems.append(f"{k}: {field} expected {e[field]!r}, got {a[field]!r}")
    return problems, len(expected), len(actual)


def main():
    jobs = select_jobs(sys.argv[1:])
    if not jobs:
        sys.exit("no migrated jobs found")
    rows, failed = [], False
    for job in jobs:
        problems, n_exp, n_act = compare(job)
        status = "PASS" if not problems else "FAIL"
        failed |= bool(problems)
        print(f"[{status}] {job['name']}: expected {n_exp} rows, got {n_act} rows, {len(problems)} mismatches")
        for p in problems[:MAX_REPORTED]:
            print(f"    {p}")
        if len(problems) > MAX_REPORTED:
            print(f"    ... and {len(problems) - MAX_REPORTED} more")
        rows.append(f"| {job['name']} | {n_exp} | {n_act} | {len(problems)} | {status} |")
    write_summary("### Results match\n\n| Job | Expected rows | Actual rows | Mismatches | Result |\n|---|---|---|---|---|\n" + "\n".join(rows))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
