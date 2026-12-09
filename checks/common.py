"""Shared helpers for the migration checks. Standard library only."""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NEW_JOBS = ROOT / "new-jobs"
OUT_DIR = ROOT / "out"
REGISTRY = json.loads((ROOT / "checks" / "jobs.json").read_text())
EVENTS = ROOT / REGISTRY["events"]


def all_jobs():
    return REGISTRY["jobs"]


def is_migrated(job):
    return (NEW_JOBS / "jobs" / job["package"]).is_dir()


def migrated_jobs():
    return [j for j in all_jobs() if is_migrated(j)]


def select_jobs(argv):
    """Jobs named on the command line, or every migrated job."""
    names = [a for a in argv if not a.startswith("-")]
    if not names:
        return migrated_jobs()
    by_name = {j["name"]: j for j in all_jobs()}
    unknown = [n for n in names if n not in by_name]
    if unknown:
        sys.exit(f"unknown job(s): {', '.join(unknown)}")
    return [by_name[n] for n in names]


def run_job(job):
    """Runs the Rust job on the shared test data; returns the output path."""
    out = OUT_DIR / f"{job['name']}.jsonl"
    subprocess.run(
        ["cargo", "run", "--release", "--quiet", "-p", job["package"], "--",
         "--input", str(EVENTS), "--output", str(out)],
        cwd=NEW_JOBS, check=True,
    )
    return out


def read_json_lines(path):
    return [json.loads(line) for line in Path(path).read_text().splitlines() if line.strip()]


def write_summary(markdown):
    """Appends to the GitHub Actions job summary when running in CI."""
    path = os.environ.get("GITHUB_STEP_SUMMARY")
    if path:
        with open(path, "a") as f:
            f.write(markdown + "\n")
