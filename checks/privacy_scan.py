#!/usr/bin/env python3
"""Privacy: no migrated job may output exact locations.

Usage: python3 checks/privacy_scan.py [job_name ...]   (default: every migrated job)

Runs each job on the test data and checks every location-like field (lat, lon, latitude,
longitude, or names ending in _lat/_lon) is on the 0.01 degree grid produced by the shared
location helper. Any finer coordinate means a raw location leaked.
"""
import re
import sys

from common import read_json_lines, run_job, select_jobs, write_summary

LOCATION_FIELD = re.compile(r"^(lat|lon|lng|latitude|longitude)$|_(lat|lon|lng|latitude|longitude)$")
GRID = 100


def on_grid(v):
    return abs(v * GRID - round(v * GRID)) < 1e-6


def main():
    jobs = select_jobs(sys.argv[1:])
    rows, failed = [], False
    for job in jobs:
        leaks = []
        for i, row in enumerate(read_json_lines(run_job(job))):
            for field, value in row.items():
                if LOCATION_FIELD.search(field) and isinstance(value, (int, float)) and not on_grid(value):
                    leaks.append(f"row {i}: {field}={value!r}")
        status = "PASS" if not leaks else "FAIL"
        failed |= bool(leaks)
        print(f"[{status}] {job['name']}: {len(leaks)} exact locations")
        for leak in leaks[:10]:
            print(f"    {leak}")
        rows.append(f"| {job['name']} | {len(leaks)} | {status} |")
    write_summary("### Privacy\n\n| Job | Exact locations | Result |\n|---|---|---|\n" + "\n".join(rows))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
