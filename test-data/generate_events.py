#!/usr/bin/env python3
"""Generates test-data/events.jsonl: ~5,000 FAKE vehicle telemetry events.

All VINs, locations and events are synthetic. The file deliberately contains
tricky cases that a migration must handle exactly like the legacy jobs:
  * duplicate deliveries (same event_id, identical payload)
  * late events (ingest_ts - event_ts > 10 minutes), plus events exactly at the cutoff
  * out-of-order events that are still on time
  * broken lines (truncated JSON, wrong types, missing/null required fields, blanks)
  * readings exactly on health thresholds and on 5-minute window boundaries
  * event types no job consumes, and old-format cabin climate events missing required fields

Deterministic: same seed -> byte-identical output.
"""
import json
import random
from pathlib import Path

SEED = 20261208
BASE_TS = 1793491200000  # 2026-11-01T00:00:00Z
HOUR = 3_600_000
LATE_CUTOFF_MS = 600_000
WINDOW_MS = 300_000

rng = random.Random(SEED)
VINS = [f"LDM0DEMO{n:09d}" for n in range(1, 41)]
events = []
counter = 0


def next_id():
    global counter
    counter += 1
    return f"evt-{counter:06d}"


def loc():
    return round(rng.uniform(33.0, 38.0), 6), round(rng.uniform(-122.5, -117.0), 6)


def ingest_delay():
    return rng.randint(200, 120_000)


def base(vin, etype, ts, lat, lon):
    return {
        "event_id": next_id(),
        "vin": vin,
        "event_type": etype,
        "event_ts": ts,
        "ingest_ts": ts + ingest_delay(),
        "lat": lat,
        "lon": lon,
    }


# Charging sessions: 2-4 sessions per car, 5-20 progress events each.
for vin in VINS:
    for s in range(rng.randint(2, 4)):
        sid = f"{vin[-4:]}-cs{s + 1}"
        ts = BASE_TS + rng.randint(0, 5 * HOUR)
        lat, lon = loc()
        for _ in range(rng.randint(5, 20)):
            e = base(vin, "charging", ts, round(lat + rng.uniform(-1e-4, 1e-4), 6), round(lon + rng.uniform(-1e-4, 1e-4), 6))
            e.update(session_id=sid, energy_kwh=round(rng.uniform(0.2, 3.5), 3))
            events.append(e)
            ts += rng.randint(30_000, 180_000)

# Battery readings: ~60 per car every 15-90s, some exactly on thresholds/boundaries.
for vin in VINS:
    ts = BASE_TS + rng.randint(0, HOUR)
    lat, lon = loc()
    soh = rng.uniform(76.0, 98.0)
    for i in range(60):
        lat, lon = round(lat + rng.uniform(-0.01, 0.01), 6), round(lon + rng.uniform(-0.01, 0.01), 6)
        e = base(vin, "battery", ts, lat, lon)
        temp = round(rng.uniform(18.0, 54.0), 1)
        reading_soh = round(soh + rng.uniform(-0.6, 0.6), 2)
        if rng.random() < 0.03:
            temp = 55.0
        if rng.random() < 0.03:
            reading_soh = 80.0
        e.update(soh_pct=reading_soh, soc_pct=round(rng.uniform(10, 100), 1), cell_temp_c=temp)
        events.append(e)
        if rng.random() < 0.05:
            ts = ts - (ts % WINDOW_MS) + WINDOW_MS  # land exactly on a window boundary
        else:
            ts += rng.randint(15_000, 90_000)

# OTA update status: 1-2 campaigns per car, progressing through states.
CAMPAIGNS = [("ota-2026-11a", "4.2.1"), ("ota-2026-11b", "4.3.0")]
for vin in VINS:
    for cid, ver in rng.sample(CAMPAIGNS, rng.randint(1, 2)):
        ts = BASE_TS + rng.randint(0, 4 * HOUR)
        path = ["queued", "downloading", "installing"]
        r = rng.random()
        if r < 0.70:
            path += ["succeeded"]
        elif r < 0.85:
            path += ["failed", "downloading", "installing", "succeeded"]
        else:
            path += ["failed", "rolled_back"]
        for status in path:
            lat, lon = loc()
            e = base(vin, "ota", ts, lat, lon)
            e.update(campaign_id=cid, target_version=ver, status=status)
            events.append(e)
            ts += rng.randint(60_000, 900_000)

# Diagnostics: trouble codes with severities 1-5.
DTCS = [("P0AA6", "BMS"), ("P0A80", "BMS"), ("P1E00", "VCU"), ("C1234", "ABS"),
        ("B1000", "BCM"), ("U0100", "GW"), ("P0562", "PDU"), ("C0561", "ESC")]
for vin in VINS:
    for _ in range(rng.randint(8, 22)):
        code, ecu = rng.choice(DTCS)
        lat, lon = loc()
        e = base(vin, "diag", BASE_TS + rng.randint(0, 6 * HOUR), lat, lon)
        e.update(dtc_code=code, severity=rng.choice([1, 1, 2, 2, 3, 3, 4, 5]), ecu=ecu)
        events.append(e)

# Old-format cabin climate events (missing outside_temp_c / hvac_kw).
for vin in rng.sample(VINS, 15):
    lat, lon = loc()
    e = base(vin, "hvac", BASE_TS + rng.randint(0, 6 * HOUR), lat, lon)
    e.update(cabin_temp_c=21.5)
    events.append(e)

# Late events: arrive more than 10 minutes after they happened (plus some exactly at the cutoff).
for e in rng.sample(events, 160):
    e["ingest_ts"] = e["event_ts"] + LATE_CUTOFF_MS + rng.randint(1, 2 * HOUR)
for e in rng.sample(events, 12):
    e["ingest_ts"] = e["event_ts"] + LATE_CUTOFF_MS

# Arrival order: by ingest time, which scrambles event-time order.
events.sort(key=lambda e: (e["ingest_ts"], e["event_id"]))
lines = [json.dumps(e, separators=(",", ":")) for e in events]

# Duplicate deliveries: identical copies re-sent shortly after.
for idx in sorted(rng.sample(range(len(lines)), 110), reverse=True):
    lines.insert(min(len(lines), idx + rng.randint(1, 40)), lines[idx])

# Broken lines.
def bad(mutate):
    e = dict(rng.choice(events))
    e["event_id"] = next_id()
    mutate(e)
    return json.dumps(e, separators=(",", ":"))

broken = []
for _ in range(6):
    broken.append(json.dumps(rng.choice(events), separators=(",", ":"))[: rng.randint(10, 60)])
for _ in range(4):
    broken.append(bad(lambda e: e.pop("vin")))
for _ in range(3):
    broken.append(bad(lambda e: e.update(vin=None)))
for _ in range(4):
    broken.append(bad(lambda e: e.update(event_ts="2026-11-01T01:00:00Z")))
for etype, field in [("charging", "energy_kwh"), ("battery", "soh_pct"), ("diag", "severity")]:
    for _ in range(2):
        def m(e, etype=etype, field=field):
            src = rng.choice([x for x in events if x["event_type"] == etype])
            e.clear(); e.update(src); e["event_id"] = next_id(); e[field] = "n/a"
        broken.append(bad(m))
broken += ["", "   ", "not json at all", "{}"]
for b in broken:
    lines.insert(rng.randint(0, len(lines)), b)

# Cabin climate readings, generated with their own RNG so every event above stays identical.
hrng = random.Random(SEED + 1)
hcount = 0


def next_hvac_id():
    global hcount
    hcount += 1
    return f"evt-h{hcount:05d}"


hvac = []
for vin in hrng.sample(VINS, 25):
    ts = BASE_TS + hrng.randint(0, 2 * HOUR)
    lat, lon = round(hrng.uniform(33.0, 38.0), 6), round(hrng.uniform(-122.5, -117.0), 6)
    outside = hrng.uniform(-18.0, 38.0)
    for _ in range(hrng.randint(10, 30)):
        lat, lon = round(lat + hrng.uniform(-0.01, 0.01), 6), round(lon + hrng.uniform(-0.01, 0.01), 6)
        kw = round(hrng.uniform(0.3, 7.5), 2)
        if hrng.random() < 0.04:
            kw = 6.0  # exactly on the high-load threshold
        cold = round(outside + hrng.uniform(-1.5, 1.5), 1)
        if hrng.random() < 0.03:
            cold = -10.0  # exactly on the cold threshold
        e = {"event_id": next_hvac_id(), "vin": vin, "event_type": "hvac", "event_ts": ts,
             "ingest_ts": ts + hrng.randint(200, 120_000), "lat": lat, "lon": lon,
             "cabin_temp_c": round(hrng.uniform(16.0, 26.0), 1), "outside_temp_c": cold, "hvac_kw": kw}
        hvac.append(e)
        if hrng.random() < 0.05:
            ts = ts - (ts % HOUR) + HOUR  # land exactly on an hour boundary
        else:
            ts += hrng.randint(60_000, 900_000)
for e in hrng.sample(hvac, 25):
    e["ingest_ts"] = e["event_ts"] + LATE_CUTOFF_MS + hrng.randint(1, 2 * HOUR)
for e in hrng.sample(hvac, 4):
    e["ingest_ts"] = e["event_ts"] + LATE_CUTOFF_MS
hvac_lines = [json.dumps(e, separators=(",", ":")) for e in hvac]
hvac_lines += hrng.sample(hvac_lines, 20)  # duplicate deliveries
for field in ["hvac_kw", "outside_temp_c", "cabin_temp_c"]:
    for _ in range(2):
        e = dict(hrng.choice(hvac)); e["event_id"] = next_hvac_id(); e[field] = "n/a"
        hvac_lines.append(json.dumps(e, separators=(",", ":")))
for _ in range(2):
    e = dict(hrng.choice(hvac)); e["event_id"] = next_hvac_id(); e.pop("hvac_kw")
    hvac_lines.append(json.dumps(e, separators=(",", ":")))
for line in hvac_lines:
    lines.insert(hrng.randint(0, len(lines)), line)

out = Path(__file__).with_name("events.jsonl")
out.write_text("\n".join(lines) + "\n")
print(f"wrote {len(lines)} lines to {out}")
