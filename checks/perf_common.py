"""Measurement and cost model shared by the cost & performance gate and the legacy baseline."""
import json
import subprocess

from common import ROOT

BASELINE = ROOT / "checks" / "perf_baseline.json"


def measure(cmd, cwd=None):
    """Runs cmd under GNU time; returns wall seconds, CPU seconds and peak memory in MB."""
    proc = subprocess.run(
        ["/usr/bin/time", "-f", "PERF %e %U %S %M", *cmd],
        cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, check=True,
    )
    line = [l for l in proc.stderr.splitlines() if l.startswith("PERF ")][-1]
    wall, user, sys_, max_kb = line.split()[1:]
    return {"wall_s": float(wall), "cpu_s": float(user) + float(sys_), "peak_mb": int(max_kb) / 1024}


def load_baseline():
    return json.loads(BASELINE.read_text())


def cost_per_billion(m, events, prices):
    """Compute cost to process one billion events, priced per vCPU-second and GB-second used."""
    cpu = m["cpu_s"] * prices["usd_per_vcpu_hour"] / 3600
    mem = (m["peak_mb"] / 1024) * m["wall_s"] * prices["usd_per_gb_hour"] / 3600
    return (cpu + mem) * 1e9 / events

