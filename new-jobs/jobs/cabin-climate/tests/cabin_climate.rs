use cabin_climate::{CabinClimate, WINDOW_MS};
use serde_json::Value;
use telemetry_core::testing::{run_lines, EventBuilder};
use telemetry_core::LATE_CUTOFF_MS;

const T0: i64 = 1_793_491_200_000;

fn hvac(id: &str, vin: &str, ts: i64, cabin: f64, outside: f64, kw: f64) -> EventBuilder {
    EventBuilder::new(id, vin, "hvac", ts)
        .set("cabin_temp_c", cabin)
        .set("outside_temp_c", outside)
        .set("hvac_kw", kw)
}

fn run(events: &[EventBuilder]) -> Vec<Value> {
    run_lines::<CabinClimate>(&events.iter().map(EventBuilder::line).collect::<Vec<_>>())
}

#[test]
fn summarizes_climate_per_car_and_hour() {
    let out = run(&[
        hvac("e1", "V1", T0, 20.0, 5.0, 1.0),
        hvac("e2", "V1", T0 + 600_000, 22.0, 3.0, 3.0),
        hvac("e3", "V1", T0 + WINDOW_MS, 21.0, 4.0, 2.0),
        hvac("e4", "V2", T0, 18.0, 10.0, 0.5),
    ]);
    assert_eq!(out.len(), 3);
    let w = &out[0];
    assert_eq!(
        (w["vin"].as_str(), w["window_start"].as_i64()),
        (Some("V1"), Some(T0))
    );
    assert_eq!(w["window_end"], T0 + WINDOW_MS);
    assert_eq!(w["reading_count"], 2);
    assert_eq!(w["avg_cabin_temp_c"], 21.0);
    assert_eq!(w["min_outside_temp_c"], 3.0);
    assert_eq!(w["avg_hvac_kw"], 2.0);
    assert_eq!(w["max_hvac_kw"], 3.0);
    assert_eq!(w["high_load"], false);
    assert_eq!(out[1]["window_start"], T0 + WINDOW_MS);
    assert_eq!(out[2]["vin"], "V2");
}

#[test]
fn windows_align_to_the_hour() {
    let out = run(&[
        hvac("e1", "V1", T0 + WINDOW_MS - 1, 20.0, 5.0, 1.0),
        hvac("e2", "V1", T0 + WINDOW_MS, 20.0, 5.0, 1.0),
    ]);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0]["window_start"], T0);
    assert_eq!(out[1]["window_start"], T0 + WINDOW_MS);
}

#[test]
fn high_load_thresholds_are_inclusive() {
    let out = run(&[
        hvac("e1", "V1", T0, 20.0, 5.0, 6.0),
        hvac("e2", "V2", T0, 20.0, -10.0, 1.0),
        hvac("e3", "V3", T0, 20.0, -9.9, 5.99),
    ]);
    let flags: Vec<_> = out.iter().map(|w| w["high_load"].clone()).collect();
    assert_eq!(flags, [true, true, false]);
}

#[test]
fn duplicate_deliveries_are_counted_once() {
    let e = hvac("e1", "V1", T0, 20.0, 5.0, 2.0);
    let out = run(&[e.clone(), e.clone(), e]);
    assert_eq!(out[0]["reading_count"], 1);
    assert_eq!(out[0]["avg_hvac_kw"], 2.0);
}

#[test]
fn late_events_are_dropped_and_cutoff_is_inclusive() {
    let out = run(&[
        hvac("e1", "V1", T0, 20.0, 5.0, 1.0),
        hvac("e2", "V1", T0 + 1_000, 22.0, 5.0, 3.0).ingest_delay_ms(LATE_CUTOFF_MS),
        hvac("e3", "V1", T0 + 2_000, 30.0, -20.0, 7.0).ingest_delay_ms(LATE_CUTOFF_MS + 1),
    ]);
    assert_eq!(out[0]["reading_count"], 2);
    assert_eq!(out[0]["avg_hvac_kw"], 2.0);
    assert_eq!(out[0]["max_hvac_kw"], 3.0);
    assert_eq!(out[0]["high_load"], false);
}

#[test]
fn broken_and_incomplete_lines_are_ignored() {
    let good = hvac("e1", "V1", T0, 20.0, 5.0, 1.0).line();
    let lines = vec![
        String::new(),
        "not json".to_owned(),
        good[..20].to_owned(),
        hvac("e2", "V1", T0, 20.0, 5.0, 1.0)
            .set("hvac_kw", "n/a")
            .line(),
        hvac("e3", "V1", T0, 20.0, 5.0, 1.0)
            .set("outside_temp_c", "n/a")
            .line(),
        hvac("e4", "V1", T0, 20.0, 5.0, 1.0)
            .set("cabin_temp_c", "n/a")
            .line(),
        hvac("e5", "V1", T0, 20.0, 5.0, 1.0)
            .set("hvac_kw", Value::Null)
            .line(),
        hvac("e6", "V1", T0, 20.0, 5.0, 1.0)
            .set("vin", Value::Null)
            .line(),
        EventBuilder::new("e7", "V1", "hvac", T0)
            .set("cabin_temp_c", 20.0)
            .line(),
        good,
    ];
    let out = run_lines::<CabinClimate>(&lines);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["reading_count"], 1);
}

#[test]
fn result_does_not_depend_on_arrival_order() {
    let events: Vec<_> = (0..12)
        .map(|i| {
            hvac(
                &format!("e{i:02}"),
                "V1",
                T0 + i * 60_000,
                16.1 + 0.7 * i as f64,
                -3.3 + 0.1 * i as f64,
                0.3 + 0.61 * i as f64,
            )
        })
        .collect();
    let mut reversed = events.clone();
    reversed.reverse();
    let mut shuffled = events.clone();
    shuffled.rotate_left(5);
    shuffled.swap(0, 7);
    let a = run(&events);
    let bits = |rows: &[Value]| -> Vec<u64> {
        rows.iter()
            .flat_map(|w| [&w["avg_cabin_temp_c"], &w["avg_hvac_kw"]])
            .map(|v| v.as_f64().unwrap_or(f64::NAN).to_bits())
            .collect()
    };
    for other in [run(&reversed), run(&shuffled)] {
        assert_eq!(a, other);
        assert_eq!(bits(&a), bits(&other));
    }
}

#[test]
fn ordering_ties_are_broken_by_event_id() {
    let out = run(&[
        hvac("e2", "V1", T0, 20.0, 5.0, 1.0)
            .set("lat", 36.999999)
            .set("lon", -121.000001),
        hvac("e1", "V1", T0, 20.0, 5.0, 1.0)
            .set("lat", 37.123456)
            .set("lon", -122.123456),
    ]);
    assert_eq!(out[0]["lat"], 37.12);
    assert_eq!(out[0]["lon"], -122.13);
}

#[test]
fn location_is_coarse_and_taken_from_window_start() {
    let out = run(&[
        hvac("e2", "V1", T0 + 1_000, 20.0, 5.0, 1.0)
            .set("lat", 36.999999)
            .set("lon", -121.000001),
        hvac("e1", "V1", T0 + 500, 20.0, 5.0, 1.0)
            .set("lat", 37.123456)
            .set("lon", -122.123456),
    ]);
    assert_eq!(out[0]["lat"], 37.12);
    assert_eq!(out[0]["lon"], -122.13);
    let keys: Vec<_> = out[0]
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    assert_eq!(keys.iter().filter(|k| k.contains("lat")).count(), 1);
}

#[test]
fn other_event_types_are_ignored() {
    let out = run(&[EventBuilder::new("e1", "V1", "battery", T0).set("soh_pct", 90.0)]);
    assert!(out.is_empty());
}
