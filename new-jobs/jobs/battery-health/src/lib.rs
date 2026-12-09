//! Battery health: averages battery readings per car in 5-minute tumbling windows (by event
//! time) and flags unhealthy batteries.
//!
//! Port of `old-jobs/.../jobs/BatteryHealth.scala`. Feeds warranty and service.

use std::collections::BTreeMap;

use serde::Serialize;
use telemetry_core::{is_on_time, CoarseLocation, Dedup, Job, RawEvent};

pub const WINDOW_MS: i64 = 5 * 60 * 1000;
pub const MIN_HEALTHY_SOH_PCT: f64 = 80.0;
pub const MAX_SAFE_CELL_TEMP_C: f64 = 55.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BatteryWindow {
    pub vin: String,
    pub window_start: i64,
    pub window_end: i64,
    pub reading_count: i64,
    pub avg_soh_pct: f64,
    pub min_soh_pct: f64,
    pub avg_soc_pct: f64,
    pub max_cell_temp_c: f64,
    pub unhealthy: bool,
    /// Last known position in the window (for routing to a service center), coarse only.
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug)]
struct Reading {
    soh_pct: f64,
    soc_pct: f64,
    cell_temp_c: f64,
    lat: f64,
    lon: f64,
}

/// Readings of one window ordered by (event_ts, event_id), so sums are taken in the same
/// order whatever the arrival order and the last entry is the latest reading.
type WindowReadings = BTreeMap<(i64, String), Reading>;

#[derive(Debug, Default)]
pub struct BatteryHealth {
    dedup: Dedup,
    windows: BTreeMap<(String, i64), WindowReadings>,
}

impl Job for BatteryHealth {
    type Output = BatteryWindow;
    const NAME: &'static str = "battery_health";

    fn accept(&mut self, event: &RawEvent) {
        let Some(env) = event.envelope_of_type("battery") else {
            return;
        };
        let (Some(soh_pct), Some(soc_pct), Some(cell_temp_c)) =
            (event.soh_pct, event.soc_pct, event.cell_temp_c)
        else {
            return;
        };
        if !self.dedup.first_seen(env.event_id) || !is_on_time(&env) {
            return;
        }

        let window_start = env.event_ts - env.event_ts.rem_euclid(WINDOW_MS);
        self.windows
            .entry((env.vin.to_owned(), window_start))
            .or_default()
            .insert(
                (env.event_ts, env.event_id.to_owned()),
                Reading {
                    soh_pct,
                    soc_pct,
                    cell_temp_c,
                    lat: env.lat,
                    lon: env.lon,
                },
            );
    }

    fn finish(self) -> Vec<BatteryWindow> {
        self.windows
            .into_iter()
            .filter_map(|((vin, window_start), readings)| {
                let (_, last) = readings.last_key_value()?;
                let loc = CoarseLocation::new(last.lat, last.lon);
                let count = readings.len() as f64;
                let rs = readings.values();
                let min_soh_pct = rs.clone().map(|r| r.soh_pct).fold(f64::INFINITY, f64::min);
                let max_cell_temp_c = rs
                    .clone()
                    .map(|r| r.cell_temp_c)
                    .fold(f64::NEG_INFINITY, f64::max);
                Some(BatteryWindow {
                    vin,
                    window_start,
                    window_end: window_start + WINDOW_MS,
                    reading_count: readings.len() as i64,
                    avg_soh_pct: rs.clone().map(|r| r.soh_pct).sum::<f64>() / count,
                    min_soh_pct,
                    avg_soc_pct: rs.map(|r| r.soc_pct).sum::<f64>() / count,
                    max_cell_temp_c,
                    unhealthy: min_soh_pct < MIN_HEALTHY_SOH_PCT
                        || max_cell_temp_c >= MAX_SAFE_CELL_TEMP_C,
                    lat: loc.lat,
                    lon: loc.lon,
                })
            })
            .collect()
    }
}
