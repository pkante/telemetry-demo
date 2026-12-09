//! Cabin climate: summarizes HVAC use per car in 1-hour tumbling windows (by event time) and
//! flags high climate load, which drains range.
//!
//! Port of `old-jobs/.../jobs/CabinClimate.scala`. Feeds range estimation and energy
//! analytics.

use std::collections::BTreeMap;

use serde::Serialize;
use telemetry_core::{is_on_time, CoarseLocation, Dedup, Job, RawEvent};

pub const WINDOW_MS: i64 = 60 * 60 * 1000;
pub const HIGH_LOAD_KW: f64 = 6.0;
pub const COLD_OUTSIDE_C: f64 = -10.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClimateWindow {
    pub vin: String,
    pub window_start: i64,
    pub window_end: i64,
    pub reading_count: i64,
    pub avg_cabin_temp_c: f64,
    pub min_outside_temp_c: f64,
    pub avg_hvac_kw: f64,
    pub max_hvac_kw: f64,
    pub high_load: bool,
    /// Where the car was at the start of the window, coarse only.
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug)]
struct Reading {
    cabin_temp_c: f64,
    outside_temp_c: f64,
    hvac_kw: f64,
    lat: f64,
    lon: f64,
}

/// Readings of one window ordered by (event_ts, event_id), so sums are taken in the same
/// order whatever the arrival order and the first entry is the earliest reading.
type WindowReadings = BTreeMap<(i64, String), Reading>;

#[derive(Debug, Default)]
pub struct CabinClimate {
    dedup: Dedup,
    windows: BTreeMap<(String, i64), WindowReadings>,
}

impl Job for CabinClimate {
    type Output = ClimateWindow;
    const NAME: &'static str = "cabin_climate";

    fn accept(&mut self, event: &RawEvent) {
        let Some(env) = event.envelope_of_type("hvac") else {
            return;
        };
        let (Some(cabin_temp_c), Some(outside_temp_c), Some(hvac_kw)) =
            (event.cabin_temp_c, event.outside_temp_c, event.hvac_kw)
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
                    cabin_temp_c,
                    outside_temp_c,
                    hvac_kw,
                    lat: env.lat,
                    lon: env.lon,
                },
            );
    }

    fn finish(self) -> Vec<ClimateWindow> {
        self.windows
            .into_iter()
            .filter_map(|((vin, window_start), readings)| {
                let (_, first) = readings.first_key_value()?;
                let loc = CoarseLocation::new(first.lat, first.lon);
                let count = readings.len() as f64;
                let rs = readings.values();
                let min_outside_temp_c = rs
                    .clone()
                    .map(|r| r.outside_temp_c)
                    .fold(f64::INFINITY, f64::min);
                let max_hvac_kw = rs
                    .clone()
                    .map(|r| r.hvac_kw)
                    .fold(f64::NEG_INFINITY, f64::max);
                Some(ClimateWindow {
                    vin,
                    window_start,
                    window_end: window_start + WINDOW_MS,
                    reading_count: readings.len() as i64,
                    avg_cabin_temp_c: rs.clone().map(|r| r.cabin_temp_c).sum::<f64>() / count,
                    min_outside_temp_c,
                    avg_hvac_kw: rs.map(|r| r.hvac_kw).sum::<f64>() / count,
                    max_hvac_kw,
                    high_load: max_hvac_kw >= HIGH_LOAD_KW || min_outside_temp_c <= COLD_OUTSIDE_C,
                    lat: loc.lat,
                    lon: loc.lon,
                })
            })
            .collect()
    }
}
