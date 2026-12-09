//! Helpers for job tests.

use serde_json::{json, Map, Value};

use crate::job::Job;

/// Builds one event as a JSON line. Starts on time (ingest 1s after the event).
#[derive(Debug, Clone)]
pub struct EventBuilder {
    fields: Map<String, Value>,
}

impl EventBuilder {
    pub fn new(event_id: &str, vin: &str, event_type: &str, event_ts: i64) -> Self {
        let mut fields = Map::new();
        fields.insert("event_id".into(), json!(event_id));
        fields.insert("vin".into(), json!(vin));
        fields.insert("event_type".into(), json!(event_type));
        fields.insert("event_ts".into(), json!(event_ts));
        fields.insert("ingest_ts".into(), json!(event_ts + 1_000));
        fields.insert("lat".into(), json!(37.123456));
        fields.insert("lon".into(), json!(-122.123456));
        Self { fields }
    }

    pub fn set(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.fields.insert(key.into(), value.into());
        self
    }

    pub fn ingest_delay_ms(self, delay: i64) -> Self {
        let event_ts = self.fields["event_ts"].as_i64().unwrap_or_default();
        self.set("ingest_ts", event_ts + delay)
    }

    pub fn line(&self) -> String {
        Value::Object(self.fields.clone()).to_string()
    }
}

/// Runs a job over JSON lines and returns its results as JSON values.
pub fn run_lines<J: Job>(lines: &[String]) -> Vec<Value> {
    let input = lines.join("\n");
    crate::runtime::run::<J, _>(input.as_bytes())
        .unwrap_or_default()
        .iter()
        .map(|row| serde_json::to_value(row).unwrap_or(Value::Null))
        .collect()
}
