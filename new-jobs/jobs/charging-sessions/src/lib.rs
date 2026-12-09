//! Charging sessions: totals energy and time for each charging session per car.
//!
//! Port of `old-jobs/.../jobs/ChargingSessions.scala`. Feeds charging experience and
//! energy reporting.

use std::collections::BTreeMap;

use serde::Serialize;
use telemetry_core::{is_on_time, CoarseLocation, Dedup, Job, RawEvent};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChargingSession {
    pub vin: String,
    pub session_id: String,
    pub start_ts: i64,
    pub end_ts: i64,
    pub duration_s: i64,
    pub total_energy_kwh: f64,
    pub event_count: i64,
    /// Charger location (where the session started), coarse only.
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug)]
struct SessionState {
    start_ts: i64,
    end_ts: i64,
    total_energy_kwh: f64,
    event_count: i64,
    /// (event_ts, event_id, lat, lon) of the earliest event; ties broken by event id.
    first: (i64, String, f64, f64),
}

#[derive(Debug, Default)]
pub struct ChargingSessions {
    dedup: Dedup,
    sessions: BTreeMap<(String, String), SessionState>,
}

impl Job for ChargingSessions {
    type Output = ChargingSession;
    const NAME: &'static str = "charging_sessions";

    fn accept(&mut self, event: &RawEvent) {
        let Some(env) = event.envelope_of_type("charging") else {
            return;
        };
        let (Some(session_id), Some(energy_kwh)) = (event.session_id.as_deref(), event.energy_kwh)
        else {
            return;
        };
        if !self.dedup.first_seen(env.event_id) || !is_on_time(&env) {
            return;
        }

        let first = (env.event_ts, env.event_id.to_owned(), env.lat, env.lon);
        let state = self
            .sessions
            .entry((env.vin.to_owned(), session_id.to_owned()))
            .or_insert_with(|| SessionState {
                start_ts: env.event_ts,
                end_ts: env.event_ts,
                total_energy_kwh: 0.0,
                event_count: 0,
                first: first.clone(),
            });
        state.start_ts = state.start_ts.min(env.event_ts);
        state.end_ts = state.end_ts.max(env.event_ts);
        state.total_energy_kwh += energy_kwh;
        state.event_count += 1;
        if (first.0, &first.1) < (state.first.0, &state.first.1) {
            state.first = first;
        }
    }

    fn finish(self) -> Vec<ChargingSession> {
        self.sessions
            .into_iter()
            .map(|((vin, session_id), s)| {
                let loc = CoarseLocation::new(s.first.2, s.first.3);
                ChargingSession {
                    vin,
                    session_id,
                    start_ts: s.start_ts,
                    end_ts: s.end_ts,
                    duration_s: (s.end_ts - s.start_ts) / 1000,
                    total_energy_kwh: s.total_energy_kwh,
                    event_count: s.event_count,
                    lat: loc.lat,
                    lon: loc.lon,
                }
            })
            .collect()
    }
}
