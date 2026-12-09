use battery_health::{BatteryHealth, WINDOW_MS};
use serde_json::Value;
use telemetry_core::testing::{run_lines, EventBuilder};
use telemetry_core::LATE_CUTOFF_MS;

/// Start of a 5-minute window.
const T0: i64 = 1_793_491_200_000;

fn reading(id: &str, vin: &str, ts: i64, soh: f64, soc: f64, temp: f64) -> EventBuilder {
    EventBuilder::new(id, vin, "battery", ts)
        .set("soh_pct", soh)
        .set("soc_pct", soc)
        .set("cell_temp_c", temp)
}

fn healthy(id: &str, vin: &str, ts: i64) -> EventBuilder {
    reading(id, vin, ts, 90.0, 50.0, 30.0)
}

fn run(events: &[EventBuilder]) -> Vec<Value> {
    run_lines::<BatteryHealth>(&events.iter().map(EventBuilder::line).collect::<Vec<_>>())
}

#[test]
fn averages_readings_per_five_minute_window() {
    let out = run(&[
        reading("e1", "V1", T0, 90.0, 40.0, 30.0),
        reading("e2", "V1", T0 + 60_000, 86.0, 60.0, 35.5),
        reading("e3", "V1", T0 + WINDOW_MS - 1, 88.0, 80.0, 31.0),
        healthy("e4", "V1", T0 + WINDOW_MS),
        healthy("e5", "V2", T0),
    ]);
    assert_eq!(out.len(), 3);
    let w = &out[0];
    assert_eq!(w["vin"], "V1");
    assert_eq!(w["window_start"], T0);
    assert_eq!(w["window_end"], T0 + WINDOW_MS);
    assert_eq!(w["reading_count"], 3);
    assert_eq!(w["avg_soh_pct"], 88.0);
    assert_eq!(w["min_soh_pct"], 86.0);
    assert_eq!(w["avg_soc_pct"], 60.0);
    assert_eq!(w["max_cell_temp_c"], 35.5);
    assert_eq!(w["unhealthy"], false);
    assert_eq!(
        (out[1]["vin"].as_str(), &out[1]["window_start"]),
        (Some("V1"), &Value::from(T0 + WINDOW_MS))
    );
    assert_eq!(out[2]["vin"], "V2");
}

#[test]
fn window_boundary_starts_new_window() {
    let out = run(&[healthy("e1", "V1", T0 - 1), healthy("e2", "V1", T0)]);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0]["window_start"], T0 - WINDOW_MS);
    assert_eq!(out[1]["window_start"], T0);
    assert_eq!(out[1]["reading_count"], 1);
}

#[test]
fn unhealthy_thresholds() {
    let flag = |soh: f64, temp: f64| {
        run(&[reading("e1", "V1", T0, soh, 50.0, temp)])[0]["unhealthy"].clone()
    };
    assert_eq!(flag(80.0, 54.9), false);
    assert_eq!(flag(79.99, 30.0), true);
    assert_eq!(flag(90.0, 55.0), true);
}

#[test]
fn duplicate_deliveries_are_counted_once() {
    let e = reading("e1", "V1", T0, 90.0, 50.0, 30.0);
    let out = run(&[
        e.clone(),
        e.clone(),
        reading("e2", "V1", T0 + 1_000, 80.0, 50.0, 30.0),
        e,
    ]);
    assert_eq!(out[0]["reading_count"], 2);
    assert_eq!(out[0]["avg_soh_pct"], 85.0);
}

#[test]
fn late_events_are_dropped_and_cutoff_is_inclusive() {
    let out = run(&[
        reading("e1", "V1", T0, 90.0, 50.0, 30.0),
        reading("e2", "V1", T0 + 1_000, 80.0, 50.0, 30.0).ingest_delay_ms(LATE_CUTOFF_MS),
        reading("e3", "V1", T0 + 2_000, 10.0, 50.0, 99.0).ingest_delay_ms(LATE_CUTOFF_MS + 1),
        healthy("e4", "V2", T0).ingest_delay_ms(LATE_CUTOFF_MS + 1),
    ]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["reading_count"], 2);
    assert_eq!(out[0]["min_soh_pct"], 80.0);
    assert_eq!(out[0]["max_cell_temp_c"], 30.0);
    assert_eq!(out[0]["unhealthy"], false);
}

#[test]
fn broken_and_incomplete_lines_are_ignored() {
    let good = healthy("e1", "V1", T0).line();
    let lines = vec![
        String::new(),
        "not json".to_owned(),
        good[..20].to_owned(),
        healthy("e2", "V1", T0).set("soh_pct", "n/a").line(),
        healthy("e3", "V1", T0).set("vin", Value::Null).line(),
        healthy("e4", "V1", T0)
            .set("cell_temp_c", Value::Null)
            .line(),
        healthy("e5", "V1", T0)
            .set("event_ts", "2026-11-01T00:00:00Z")
            .line(),
        good,
    ];
    let out = run_lines::<BatteryHealth>(&lines);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["reading_count"], 1);
}

#[test]
fn result_does_not_depend_on_arrival_order() {
    let events = vec![
        reading("e1", "V1", T0 + 60_000, 90.1, 40.0, 30.0).set("lat", 35.5),
        reading("e2", "V1", T0, 85.3, 50.0, 31.0).set("lat", 36.5),
        reading("e3", "V1", T0 + 30_000, 87.7, 60.0, 32.0),
        reading("e4", "V1", T0 + 60_000, 88.9, 70.0, 33.0).set("lat", 34.5),
    ];
    let mut reversed = events.clone();
    reversed.reverse();
    assert_eq!(run(&events), run(&reversed));
}

#[test]
fn averages_are_bit_identical_in_any_arrival_order() {
    let events = vec![
        reading("e1", "V1", T0, 0.1, 0.1, 30.0),
        reading("e2", "V1", T0 + 1_000, 0.2, 0.2, 30.0),
        reading("e3", "V1", T0 + 2_000, 0.3, 0.3, 30.0),
    ];
    let mut reversed = events.clone();
    reversed.reverse();
    let (a, b) = (run(&events), run(&reversed));
    assert_eq!(a[0]["avg_soh_pct"].as_f64(), b[0]["avg_soh_pct"].as_f64());
    assert_eq!(a[0]["avg_soc_pct"].as_f64(), b[0]["avg_soc_pct"].as_f64());
}

#[test]
fn location_is_coarse_and_taken_from_last_reading() {
    let out = run(&[
        healthy("e2", "V1", T0 + 2_000)
            .set("lat", 37.123456)
            .set("lon", -122.123456),
        healthy("e1", "V1", T0 + 1_000)
            .set("lat", 36.999999)
            .set("lon", -121.000001),
    ]);
    assert_eq!(out[0]["lat"], 37.12);
    assert_eq!(out[0]["lon"], -122.13);
}

#[test]
fn location_tie_on_event_time_is_broken_by_event_id() {
    let out = run(&[
        healthy("e9", "V1", T0)
            .set("lat", 35.555555)
            .set("lon", -120.555555),
        healthy("e1", "V1", T0)
            .set("lat", 36.111111)
            .set("lon", -121.111111),
    ]);
    assert_eq!(out[0]["lat"], 35.55);
    assert_eq!(out[0]["lon"], -120.56);
}

#[test]
fn other_event_types_are_ignored() {
    let out = run(&[EventBuilder::new("e1", "V1", "charging", T0)
        .set("session_id", "s1")
        .set("energy_kwh", 1.0)]);
    assert!(out.is_empty());
}
