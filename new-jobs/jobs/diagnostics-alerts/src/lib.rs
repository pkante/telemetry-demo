//! Diagnostics alerts: flags cars reporting critical trouble codes.
//!
//! Port of `old-jobs/.../jobs/DiagnosticsAlerts.scala`. Feeds proactive service outreach.

use std::collections::BTreeMap;

use serde::Serialize;
use telemetry_core::{is_on_time, CoarseLocation, Dedup, Job, RawEvent};

/// Severity at or above which every trouble code is critical.
pub const CRITICAL_SEVERITY: i32 = 4;
/// High-voltage and drive-unit codes that are critical at any severity.
pub const ALWAYS_CRITICAL_CODES: [&str; 3] = ["P0AA6", "P0A80", "P1E00"];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiagnosticsAlert {
    pub vin: String,
    pub dtc_code: String,
    /// ECU that reported the first occurrence.
    pub ecu: String,
    pub first_seen_ts: i64,
    pub last_seen_ts: i64,
    pub occurrences: i64,
    pub max_severity: i32,
    /// Location of the first occurrence, coarse only.
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug)]
struct AlertState {
    first_seen_ts: i64,
    last_seen_ts: i64,
    occurrences: i64,
    max_severity: i32,
    /// (event_ts, event_id, ecu, lat, lon) of the earliest event; ties broken by event id.
    first: (i64, String, String, f64, f64),
}

#[derive(Debug, Default)]
pub struct DiagnosticsAlerts {
    dedup: Dedup,
    alerts: BTreeMap<(String, String), AlertState>,
}

fn is_critical(dtc_code: &str, severity: i32) -> bool {
    severity >= CRITICAL_SEVERITY || ALWAYS_CRITICAL_CODES.contains(&dtc_code)
}

impl Job for DiagnosticsAlerts {
    type Output = DiagnosticsAlert;
    const NAME: &'static str = "diagnostics_alerts";

    fn accept(&mut self, event: &RawEvent) {
        let Some(env) = event.envelope_of_type("diag") else {
            return;
        };
        let (Some(dtc_code), Some(severity), Some(ecu)) = (
            event.dtc_code.as_deref(),
            event.severity,
            event.ecu.as_deref(),
        ) else {
            return;
        };
        if !self.dedup.first_seen(env.event_id) || !is_on_time(&env) {
            return;
        }
        if !is_critical(dtc_code, severity) {
            return;
        }

        let first = (
            env.event_ts,
            env.event_id.to_owned(),
            ecu.to_owned(),
            env.lat,
            env.lon,
        );
        let state = self
            .alerts
            .entry((env.vin.to_owned(), dtc_code.to_owned()))
            .or_insert_with(|| AlertState {
                first_seen_ts: env.event_ts,
                last_seen_ts: env.event_ts,
                occurrences: 0,
                max_severity: severity,
                first: first.clone(),
            });
        state.first_seen_ts = state.first_seen_ts.min(env.event_ts);
        state.last_seen_ts = state.last_seen_ts.max(env.event_ts);
        state.occurrences += 1;
        state.max_severity = state.max_severity.max(severity);
        if (first.0, &first.1) < (state.first.0, &state.first.1) {
            state.first = first;
        }
    }

    fn finish(self) -> Vec<DiagnosticsAlert> {
        self.alerts
            .into_iter()
            .map(|((vin, dtc_code), s)| {
                let (_, _, ecu, lat, lon) = s.first;
                let loc = CoarseLocation::new(lat, lon);
                DiagnosticsAlert {
                    vin,
                    dtc_code,
                    ecu,
                    first_seen_ts: s.first_seen_ts,
                    last_seen_ts: s.last_seen_ts,
                    occurrences: s.occurrences,
                    max_severity: s.max_severity,
                    lat: loc.lat,
                    lon: loc.lon,
                }
            })
            .collect()
    }
}
