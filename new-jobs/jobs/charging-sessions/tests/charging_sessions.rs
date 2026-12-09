use charging_sessions::ChargingSessions;
use serde_json::Value;
use telemetry_core::testing::{run_lines, EventBuilder};
use telemetry_core::LATE_CUTOFF_MS;

const T0: i64 = 1_793_491_200_000;

fn charge(id: &str, vin: &str, session: &str, ts: i64, kwh: f64) -> EventBuilder {
    EventBuilder::new(id, vin, "charging", ts)
        .set("session_id", session)
        .set("energy_kwh", kwh)
}

fn run(events: &[EventBuilder]) -> Vec<Value> {
    run_lines::<ChargingSessions>(&events.iter().map(EventBuilder::line).collect::<Vec<_>>())
}

#[test]
fn totals_energy_and_time_per_session() {
    let out = run(&[
        charge("e1", "V1", "s1", T0, 1.0),
        charge("e2", "V1", "s1", T0 + 90_500, 2.5),
        charge("e3", "V1", "s2", T0 + 5_000, 0.5),
        charge("e4", "V2", "s1", T0, 4.0),
    ]);
    assert_eq!(out.len(), 3);
    let s = &out[0];
    assert_eq!(
        (s["vin"].as_str(), s["session_id"].as_str()),
        (Some("V1"), Some("s1"))
    );
    assert_eq!(s["total_energy_kwh"], 3.5);
    assert_eq!(s["event_count"], 2);
    assert_eq!(s["duration_s"], 90);
}

#[test]
fn duplicate_deliveries_are_counted_once() {
    let e = charge("e1", "V1", "s1", T0, 1.0);
    let out = run(&[e.clone(), e.clone(), e]);
    assert_eq!(out[0]["total_energy_kwh"], 1.0);
    assert_eq!(out[0]["event_count"], 1);
}

#[test]
fn late_events_are_dropped_and_cutoff_is_inclusive() {
    let out = run(&[
        charge("e1", "V1", "s1", T0, 1.0),
        charge("e2", "V1", "s1", T0 + 1_000, 2.0).ingest_delay_ms(LATE_CUTOFF_MS),
        charge("e3", "V1", "s1", T0 + 2_000, 4.0).ingest_delay_ms(LATE_CUTOFF_MS + 1),
    ]);
    assert_eq!(out[0]["total_energy_kwh"], 3.0);
    assert_eq!(out[0]["end_ts"], T0 + 1_000);
}

#[test]
fn broken_and_incomplete_lines_are_ignored() {
    let good = charge("e1", "V1", "s1", T0, 1.0).line();
    let lines = vec![
        String::new(),
        "not json".to_owned(),
        good[..20].to_owned(),
        charge("e2", "V1", "s1", T0, 1.0)
            .set("energy_kwh", "n/a")
            .line(),
        charge("e3", "V1", "s1", T0, 1.0)
            .set("vin", Value::Null)
            .line(),
        good,
    ];
    let out = run_lines::<ChargingSessions>(&lines);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["event_count"], 1);
}

#[test]
fn result_does_not_depend_on_arrival_order() {
    let events = vec![
        charge("e1", "V1", "s1", T0 + 60_000, 1.0),
        charge("e2", "V1", "s1", T0, 2.0),
        charge("e3", "V1", "s1", T0 + 30_000, 3.0),
    ];
    let mut reversed = events.clone();
    reversed.reverse();
    assert_eq!(run(&events), run(&reversed));
}

#[test]
fn location_is_coarse_and_taken_from_session_start() {
    let out = run(&[
        charge("e2", "V1", "s1", T0 + 1_000, 1.0)
            .set("lat", 36.999999)
            .set("lon", -121.000001),
        charge("e1", "V1", "s1", T0, 1.0)
            .set("lat", 37.123456)
            .set("lon", -122.123456),
    ]);
    assert_eq!(out[0]["lat"], 37.12);
    assert_eq!(out[0]["lon"], -122.13);
}

#[test]
fn other_event_types_are_ignored() {
    let out = run(&[EventBuilder::new("e1", "V1", "battery", T0).set("soh_pct", 90.0)]);
    assert!(out.is_empty());
}
