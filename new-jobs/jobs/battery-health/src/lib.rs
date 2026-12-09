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
struct WindowState {
    reading_count: i64,
    sum_soh_pct: f64,
    min_soh_pct: f64,
    sum_soc_pct: f64,
    max_cell_temp_c: f64,
    /// (event_ts, event_id, lat, lon) of the latest reading; ties broken by event id.
    last: (i64, String, f64, f64),
}

#[derive(Debug, Default)]
pub struct BatteryHealth {
    dedup: Dedup,
    windows: BTreeMap<(String, i64), WindowState>,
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
        let last = (env.event_ts, env.event_id.to_owned(), env.lat, env.lon);
        let state = self
            .windows
            .entry((env.vin.to_owned(), window_start))
            .or_insert_with(|| WindowState {
                reading_count: 0,
                sum_soh_pct: 0.0,
                min_soh_pct: soh_pct,
                sum_soc_pct: 0.0,
                max_cell_temp_c: cell_temp_c,
                last: last.clone(),
            });
        state.reading_count += 1;
        state.sum_soh_pct += soh_pct;
        state.min_soh_pct = state.min_soh_pct.min(soh_pct);
        state.sum_soc_pct += soc_pct;
        state.max_cell_temp_c = state.max_cell_temp_c.max(cell_temp_c);
        if (last.0, &last.1) > (state.last.0, &state.last.1) {
            state.last = last;
        }
    }

    fn finish(self) -> Vec<BatteryWindow> {
        self.windows
            .into_iter()
            .map(|((vin, window_start), w)| {
                let loc = CoarseLocation::new(w.last.2, w.last.3);
                let count = w.reading_count as f64;
                BatteryWindow {
                    vin,
                    window_start,
                    window_end: window_start + WINDOW_MS,
                    reading_count: w.reading_count,
                    avg_soh_pct: w.sum_soh_pct / count,
                    min_soh_pct: w.min_soh_pct,
                    avg_soc_pct: w.sum_soc_pct / count,
                    max_cell_temp_c: w.max_cell_temp_c,
                    unhealthy: w.min_soh_pct < MIN_HEALTHY_SOH_PCT
                        || w.max_cell_temp_c >= MAX_SAFE_CELL_TEMP_C,
                    lat: loc.lat,
                    lon: loc.lon,
                }
            })
            .collect()
    }
}
