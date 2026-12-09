#!/usr/bin/env python3
"""Job inventory: every migrated job is complete.

A migrated job (new-jobs/jobs/<package>/) must have:
  * an entry in checks/jobs.json and recorded expected results
  * its own integration tests in tests/*.rs, covering duplicates, late events and broken lines
  * a Kubernetes manifest in new-jobs/deploy/k8s/<package>.yaml
"""
import sys

from common import NEW_JOBS, ROOT, all_jobs, write_summary

TRICKY_CASES = {"duplicate": "duplicates", "late": "late events", "broken": "broken lines"}


def main():
    registered = {j["package"]: j for j in all_jobs()}
    problems = []
    packages = sorted(p.name for p in (NEW_JOBS / "jobs").iterdir() if p.is_dir())
    for pkg in packages:
        job = registered.get(pkg)
        if job is None:
            problems.append(f"{pkg}: not registered in checks/jobs.json")
            continue
        if not (ROOT / "test-data" / "expected" / f"{job['name']}.jsonl").exists():
            problems.append(f"{pkg}: no expected results for {job['name']}")
        tests = list((NEW_JOBS / "jobs" / pkg / "tests").glob("*.rs"))
        if not tests:
            problems.append(f"{pkg}: no integration tests in tests/")
        source = "\n".join(t.read_text() for t in tests).lower()
        for needle, label in TRICKY_CASES.items():
            if tests and f"fn {needle}" not in source and f"_{needle}" not in source:
                problems.append(f"{pkg}: no test covering {label} (test name containing '{needle}')")
        if not (NEW_JOBS / "deploy" / "k8s" / f"{pkg}.yaml").exists():
            problems.append(f"{pkg}: no deploy/k8s/{pkg}.yaml")

    migrated = len(packages)
    print(f"{migrated}/{len(registered)} jobs migrated: {', '.join(packages)}")
    for p in problems:
        print(f"  FAIL {p}")
    write_summary(f"### Job inventory\n\n{migrated}/{len(registered)} jobs migrated. {len(problems)} problems.")
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
