use cabin_climate::{CabinClimate, WINDOW_MS};
use serde_json::Value;
use telemetry_core::testing::{run_lines, EventBuilder};
use telemetry_core::LATE_CUTOFF_MS;

const T0: i64 = 1_793_491_200_000;

fn reading(id: &str, vin: &str, ts: i64, cabin: f64, outside: f64, kw: f64) -> EventBuilder {
    EventBuilder::new(id, vin, "hvac", ts)
        .set("cabin_temp_c", cabin)
        .set("outside_temp_c", outside)
        .set("hvac_kw", kw)
}

fn mild(id: &str, vin: &str, ts: i64) -> EventBuilder {
    reading(id, vin, ts, 21.0, 15.0, 2.0)
}

fn run(events: &[EventBuilder]) -> Vec<Value> {
    run_lines::<CabinClimate>(&events.iter().map(EventBuilder::line).collect::<Vec<_>>())
}

#[test]
fn summarizes_readings_per_hourly_window() {
    let out = run(&[
        reading("e1", "V1", T0, 20.0, 10.0, 2.0),
        reading("e2", "V1", T0 + 30 * 60_000, 22.0, 8.0, 4.0),
        reading("e3", "V2", T0, 19.0, 12.0, 1.0),
    ]);
    assert_eq!(out.len(), 2);
    let w = &out[0];
    assert_eq!(w["vin"], "V1");
    assert_eq!(w["window_start"], T0);
    assert_eq!(w["window_end"], T0 + WINDOW_MS);
    assert_eq!(w["reading_count"], 2);
    assert_eq!(w["avg_cabin_temp_c"], 21.0);
    assert_eq!(w["min_outside_temp_c"], 8.0);
    assert_eq!(w["avg_hvac_kw"], 3.0);
    assert_eq!(w["max_hvac_kw"], 4.0);
    assert_eq!(w["high_load"], false);
}

#[test]
fn window_boundary_starts_new_window() {
    let out = run(&[
        mild("e1", "V1", T0 + WINDOW_MS - 1),
        mild("e2", "V1", T0 + WINDOW_MS),
    ]);
    assert_eq!(out.len(), 2);
    assert_eq!(out[1]["window_start"], T0 + WINDOW_MS);
}

#[test]
fn high_load_thresholds_are_inclusive() {
    let out = run(&[
        reading("e1", "V1", T0, 21.0, 15.0, 6.0),
        reading("e2", "V2", T0, 21.0, -10.0, 1.0),
        reading("e3", "V3", T0, 21.0, -9.99, 5.99),
    ]);
    let flags: Vec<_> = out.iter().map(|w| w["high_load"].clone()).collect();
    assert_eq!(flags, [true, true, false]);
}

#[test]
fn duplicate_deliveries_are_counted_once() {
    let e = reading("e1", "V1", T0, 20.0, 10.0, 3.0);
    let out = run(&[e.clone(), e.clone(), e]);
    assert_eq!(out[0]["reading_count"], 1);
    assert_eq!(out[0]["avg_hvac_kw"], 3.0);
}

#[test]
fn late_events_are_dropped_and_cutoff_is_inclusive() {
    let out = run(&[
        reading("e1", "V1", T0, 20.0, 10.0, 1.0),
        reading("e2", "V1", T0 + 1_000, 20.0, 10.0, 3.0).ingest_delay_ms(LATE_CUTOFF_MS),
        reading("e3", "V1", T0 + 2_000, 20.0, -30.0, 9.0).ingest_delay_ms(LATE_CUTOFF_MS + 1),
    ]);
    assert_eq!(out[0]["reading_count"], 2);
    assert_eq!(out[0]["max_hvac_kw"], 3.0);
    assert_eq!(out[0]["high_load"], false);
}

#[test]
fn broken_and_incomplete_lines_are_ignored() {
    let good = mild("e1", "V1", T0).line();
    let lines = vec![
        String::new(),
        "not json".to_owned(),
        good[..20].to_owned(),
        mild("e2", "V1", T0).set("hvac_kw", "n/a").line(),
        mild("e3", "V1", T0).set("vin", Value::Null).line(),
        EventBuilder::new("e4", "V1", "hvac", T0)
            .set("cabin_temp_c", 21.0)
            .set("hvac_kw", 2.0)
            .line(),
        good,
    ];
    let out = run_lines::<CabinClimate>(&lines);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["reading_count"], 1);
}

#[test]
fn result_does_not_depend_on_arrival_order() {
    let events = vec![
        reading("e1", "V1", T0 + 60_000, 20.1, 10.0, 0.1),
        reading("e2", "V1", T0, 20.2, 9.0, 0.2),
        reading("e3", "V1", T0 + 30_000, 20.3, 8.0, 0.3),
        reading("e4", "V1", T0 + 90_000, 20.7, 7.0, 0.7),
    ];
    let mut reversed = events.clone();
    reversed.reverse();
    let mut rotated = events.clone();
    rotated.rotate_left(2);
    let expected = run(&events);
    assert_eq!(run(&reversed), expected);
    assert_eq!(run(&rotated), expected);
}

#[test]
fn location_is_coarse_and_taken_from_first_reading() {
    let out = run(&[
        mild("e2", "V1", T0 + 1_000)
            .set("lat", 36.999999)
            .set("lon", -121.000001),
        mild("e1", "V1", T0)
            .set("lat", 37.123456)
            .set("lon", -122.123456),
    ]);
    assert_eq!(out[0]["lat"], 37.12);
    assert_eq!(out[0]["lon"], -122.13);
}

#[test]
fn location_tie_on_event_time_is_broken_by_event_id() {
    let out = run(&[
        mild("e2", "V1", T0).set("lat", 36.5).set("lon", -121.5),
        mild("e1", "V1", T0).set("lat", 37.5).set("lon", -122.5),
    ]);
    assert_eq!(out[0]["lat"], 37.5);
    assert_eq!(out[0]["lon"], -122.5);
}

#[test]
fn other_event_types_are_ignored() {
    let out = run(&[EventBuilder::new("e1", "V1", "battery", T0).set("hvac_kw", 9.0)]);
    assert!(out.is_empty());
}
