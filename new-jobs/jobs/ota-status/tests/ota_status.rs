use ota_status::OtaStatus;
use serde_json::Value;
use telemetry_core::testing::{run_lines, EventBuilder};
use telemetry_core::LATE_CUTOFF_MS;

const T0: i64 = 1_793_491_200_000;

fn ota(id: &str, vin: &str, campaign: &str, ts: i64, status: &str) -> EventBuilder {
    EventBuilder::new(id, vin, "ota", ts)
        .set("campaign_id", campaign)
        .set("target_version", "4.3.0")
        .set("status", status)
}

fn run(events: &[EventBuilder]) -> Vec<Value> {
    run_lines::<OtaStatus>(&events.iter().map(EventBuilder::line).collect::<Vec<_>>())
}

#[test]
fn reports_latest_status_per_car_and_campaign() {
    let out = run(&[
        ota("e1", "V1", "c1", T0, "queued"),
        ota("e2", "V1", "c1", T0 + 60_000, "downloading"),
        ota("e3", "V1", "c1", T0 + 120_000, "succeeded"),
        ota("e4", "V1", "c2", T0, "queued").set("target_version", "4.4.0"),
        ota("e5", "V2", "c1", T0, "failed"),
    ]);
    assert_eq!(out.len(), 3);
    let s = &out[0];
    assert_eq!(
        (s["vin"].as_str(), s["campaign_id"].as_str()),
        (Some("V1"), Some("c1"))
    );
    assert_eq!(s["status"], "succeeded");
    assert_eq!(s["target_version"], "4.3.0");
    assert_eq!(s["status_ts"], T0 + 120_000);
    assert_eq!(s["event_count"], 3);
    assert_eq!(out[1]["campaign_id"], "c2");
    assert_eq!(out[1]["target_version"], "4.4.0");
    assert_eq!(out[2]["vin"], "V2");
    assert_eq!(out[2]["status"], "failed");
}

#[test]
fn duplicate_deliveries_are_counted_once() {
    let e = ota("e1", "V1", "c1", T0, "queued");
    let out = run(&[e.clone(), e.clone(), e]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["event_count"], 1);
}

#[test]
fn late_events_are_kept_on_both_sides_of_the_cutoff() {
    let out = run(&[
        ota("e1", "V1", "c1", T0, "queued"),
        ota("e2", "V1", "c1", T0 + 1_000, "downloading").ingest_delay_ms(LATE_CUTOFF_MS),
        ota("e3", "V1", "c1", T0 + 2_000, "failed").ingest_delay_ms(LATE_CUTOFF_MS + 1),
    ]);
    assert_eq!(out[0]["event_count"], 3);
    assert_eq!(out[0]["status"], "failed");
    assert_eq!(out[0]["status_ts"], T0 + 2_000);
}

#[test]
fn late_rollback_arriving_after_newer_status_does_not_override_it() {
    let out = run(&[
        ota("e2", "V1", "c1", T0 + 60_000, "succeeded"),
        ota("e1", "V1", "c1", T0, "rolled_back").ingest_delay_ms(3_600_000),
    ]);
    assert_eq!(out[0]["status"], "succeeded");
    assert_eq!(out[0]["event_count"], 2);
}

#[test]
fn broken_and_incomplete_lines_are_ignored() {
    let good = ota("e1", "V1", "c1", T0, "queued").line();
    let lines = vec![
        String::new(),
        "not json".to_owned(),
        good[..20].to_owned(),
        ota("e2", "V1", "c1", T0, "queued")
            .set("event_ts", "2026-11-01T00:00:00Z")
            .line(),
        ota("e3", "V1", "c1", T0, "queued")
            .set("vin", Value::Null)
            .line(),
        ota("e4", "V1", "c1", T0, "queued")
            .set("status", Value::Null)
            .line(),
        ota("e5", "V1", "c1", T0, "queued")
            .set("target_version", Value::Null)
            .line(),
        ota("e6", "V1", "c1", T0, "queued")
            .set("lat", Value::Null)
            .line(),
        good,
    ];
    let out = run_lines::<OtaStatus>(&lines);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["event_count"], 1);
}

#[test]
fn result_does_not_depend_on_arrival_order() {
    let events = vec![
        ota("e1", "V1", "c1", T0 + 60_000, "installing"),
        ota("e2", "V1", "c1", T0, "queued"),
        ota("e3", "V1", "c1", T0 + 30_000, "downloading"),
        ota("e4", "V2", "c1", T0, "queued"),
    ];
    let mut reversed = events.clone();
    reversed.reverse();
    assert_eq!(run(&events), run(&reversed));
}

#[test]
fn same_timestamp_ties_are_broken_by_event_id() {
    let a = ota("e1", "V1", "c1", T0, "failed");
    let b = ota("e2", "V1", "c1", T0, "succeeded");
    assert_eq!(run(&[a.clone(), b.clone()])[0]["status"], "succeeded");
    assert_eq!(run(&[b, a])[0]["status"], "succeeded");
}

#[test]
fn output_has_no_location_fields() {
    let out = run(&[ota("e1", "V1", "c1", T0, "queued")]);
    let row = out[0].as_object().expect("row is an object");
    assert!(!row.contains_key("lat") && !row.contains_key("lon"));
}

#[test]
fn other_event_types_are_ignored() {
    let out = run(&[EventBuilder::new("e1", "V1", "battery", T0).set("soh_pct", 90.0)]);
    assert!(out.is_empty());
}
