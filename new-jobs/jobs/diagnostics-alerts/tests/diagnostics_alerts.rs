use diagnostics_alerts::DiagnosticsAlerts;
use serde_json::Value;
use telemetry_core::testing::{run_lines, EventBuilder};
use telemetry_core::LATE_CUTOFF_MS;

const T0: i64 = 1_793_491_200_000;

fn diag(id: &str, vin: &str, code: &str, ts: i64, severity: i32) -> EventBuilder {
    EventBuilder::new(id, vin, "diag", ts)
        .set("dtc_code", code)
        .set("severity", severity)
        .set("ecu", "BCM")
}

fn run(events: &[EventBuilder]) -> Vec<Value> {
    run_lines::<DiagnosticsAlerts>(&events.iter().map(EventBuilder::line).collect::<Vec<_>>())
}

#[test]
fn aggregates_critical_codes_per_car_and_code() {
    let out = run(&[
        diag("e1", "V1", "B1000", T0, 4),
        diag("e2", "V1", "B1000", T0 + 60_000, 5),
        diag("e3", "V1", "B1000", T0 + 30_000, 4),
        diag("e4", "V1", "C0561", T0, 5),
        diag("e5", "V2", "B1000", T0, 4),
    ]);
    assert_eq!(out.len(), 3);
    let a = &out[0];
    assert_eq!(
        (a["vin"].as_str(), a["dtc_code"].as_str()),
        (Some("V1"), Some("B1000"))
    );
    assert_eq!(a["first_seen_ts"], T0);
    assert_eq!(a["last_seen_ts"], T0 + 60_000);
    assert_eq!(a["occurrences"], 3);
    assert_eq!(a["max_severity"], 5);
    assert_eq!(a["ecu"], "BCM");
    assert_eq!(out[1]["dtc_code"], "C0561");
    assert_eq!(out[2]["vin"], "V2");
}

#[test]
fn only_critical_severity_or_always_critical_codes_alert() {
    let out = run(&[
        diag("e1", "V1", "B1000", T0, 3),
        diag("e2", "V1", "C0561", T0, 4),
        diag("e3", "V1", "P0AA6", T0, 1),
        diag("e4", "V1", "P0A80", T0, 2),
        diag("e5", "V1", "P1E00", T0, 0),
    ]);
    let codes: Vec<_> = out.iter().filter_map(|r| r["dtc_code"].as_str()).collect();
    assert_eq!(codes, ["C0561", "P0A80", "P0AA6", "P1E00"]);
    let p0a80 = &out[1];
    assert_eq!(p0a80["max_severity"], 2);
}

#[test]
fn non_critical_events_do_not_change_an_alert() {
    let out = run(&[
        diag("e1", "V1", "B1000", T0 + 10_000, 4),
        diag("e2", "V1", "B1000", T0, 2),
        diag("e3", "V1", "B1000", T0 + 20_000, 3),
    ]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["first_seen_ts"], T0 + 10_000);
    assert_eq!(out[0]["last_seen_ts"], T0 + 10_000);
    assert_eq!(out[0]["occurrences"], 1);
}

#[test]
fn duplicate_deliveries_are_counted_once() {
    let e = diag("e1", "V1", "B1000", T0, 5);
    let out = run(&[e.clone(), e.clone(), e]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["occurrences"], 1);
}

#[test]
fn late_events_are_dropped_and_cutoff_is_inclusive() {
    let out = run(&[
        diag("e1", "V1", "B1000", T0, 4),
        diag("e2", "V1", "B1000", T0 + 1_000, 5).ingest_delay_ms(LATE_CUTOFF_MS),
        diag("e3", "V1", "B1000", T0 + 2_000, 6).ingest_delay_ms(LATE_CUTOFF_MS + 1),
        diag("e4", "V1", "C0561", T0, 5).ingest_delay_ms(LATE_CUTOFF_MS + 1),
    ]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["occurrences"], 2);
    assert_eq!(out[0]["last_seen_ts"], T0 + 1_000);
    assert_eq!(out[0]["max_severity"], 5);
}

#[test]
fn broken_and_incomplete_lines_are_ignored() {
    let good = diag("e1", "V1", "B1000", T0, 5).line();
    let lines = vec![
        String::new(),
        "not json".to_owned(),
        good[..20].to_owned(),
        diag("e2", "V1", "B1000", T0, 5)
            .set("severity", "high")
            .line(),
        diag("e3", "V1", "B1000", T0, 5)
            .set("vin", Value::Null)
            .line(),
        diag("e4", "V1", "B1000", T0, 5)
            .set("ecu", Value::Null)
            .line(),
        diag("e5", "V1", "B1000", T0, 5)
            .set("dtc_code", Value::Null)
            .line(),
        good,
    ];
    let out = run_lines::<DiagnosticsAlerts>(&lines);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["occurrences"], 1);
}

#[test]
fn result_does_not_depend_on_arrival_order() {
    let events = vec![
        diag("e1", "V1", "B1000", T0 + 60_000, 4).set("ecu", "BCM2"),
        diag("e2", "V1", "B1000", T0, 5).set("lat", 36.5),
        diag("e3", "V1", "B1000", T0 + 30_000, 6),
        diag("e4", "V1", "P0AA6", T0, 1),
    ];
    let mut reversed = events.clone();
    reversed.reverse();
    assert_eq!(run(&events), run(&reversed));
}

#[test]
fn earliest_event_ties_are_broken_by_event_id() {
    let events = vec![
        diag("e2", "V1", "B1000", T0, 4)
            .set("ecu", "ECU_B")
            .set("lat", 35.0),
        diag("e1", "V1", "B1000", T0, 4)
            .set("ecu", "ECU_A")
            .set("lat", 34.0),
    ];
    let mut reversed = events.clone();
    reversed.reverse();
    for order in [events, reversed] {
        let out = run(&order);
        assert_eq!(out[0]["ecu"], "ECU_A");
        assert_eq!(out[0]["lat"], 34.0);
    }
}

#[test]
fn location_is_coarse_and_taken_from_first_occurrence() {
    let out = run(&[
        diag("e2", "V1", "B1000", T0 + 1_000, 5)
            .set("lat", 36.999999)
            .set("lon", -121.000001),
        diag("e1", "V1", "B1000", T0, 5)
            .set("lat", 37.123456)
            .set("lon", -122.123456),
    ]);
    assert_eq!(out[0]["lat"], 37.12);
    assert_eq!(out[0]["lon"], -122.13);
}

#[test]
fn other_event_types_are_ignored() {
    let out = run(&[EventBuilder::new("e1", "V1", "battery", T0)
        .set("dtc_code", "P0AA6")
        .set("severity", 5)
        .set("ecu", "BMS")]);
    assert!(out.is_empty());
}
