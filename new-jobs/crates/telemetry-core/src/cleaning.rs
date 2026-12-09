use std::collections::HashSet;

use crate::event::Envelope;

/// Events that arrive more than this long after they happened are late.
pub const LATE_CUTOFF_MS: i64 = 10 * 60 * 1000;

/// True if the event arrived within [`LATE_CUTOFF_MS`] of when it happened (inclusive).
pub fn is_on_time(e: &Envelope<'_>) -> bool {
    e.ingest_ts - e.event_ts <= LATE_CUTOFF_MS
}

/// Kafka delivers at-least-once, so the same event can arrive more than once.
/// `Dedup` remembers event ids it has seen.
#[derive(Debug, Default)]
pub struct Dedup {
    seen: HashSet<String>,
}

impl Dedup {
    /// Returns true the first time an event id is seen, false for every repeat.
    pub fn first_seen(&mut self, event_id: &str) -> bool {
        if self.seen.contains(event_id) {
            return false;
        }
        self.seen.insert(event_id.to_owned());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(event_ts: i64, ingest_ts: i64) -> Envelope<'static> {
        Envelope {
            event_id: "e",
            vin: "v",
            event_type: "t",
            event_ts,
            ingest_ts,
            lat: 0.0,
            lon: 0.0,
        }
    }

    #[test]
    fn late_cutoff_is_inclusive() {
        assert!(is_on_time(&env(0, LATE_CUTOFF_MS)));
        assert!(!is_on_time(&env(0, LATE_CUTOFF_MS + 1)));
    }

    #[test]
    fn dedup_accepts_each_id_once() {
        let mut d = Dedup::default();
        assert!(d.first_seen("a"));
        assert!(!d.first_seen("a"));
        assert!(d.first_seen("b"));
    }
}
