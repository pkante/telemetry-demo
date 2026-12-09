use serde::Deserialize;

/// One vehicle-to-cloud telemetry event as it arrives on the wire.
///
/// Every field is optional at the parsing stage; jobs decide which fields they require
/// (see [`RawEvent::envelope`]). A line whose JSON is invalid, or whose fields have the
/// wrong type, is rejected by [`parse_line`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct RawEvent {
    pub event_id: Option<String>,
    pub vin: Option<String>,
    pub event_type: Option<String>,
    pub event_ts: Option<i64>,
    pub ingest_ts: Option<i64>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    // charging
    pub session_id: Option<String>,
    pub energy_kwh: Option<f64>,
    // battery
    pub soh_pct: Option<f64>,
    pub soc_pct: Option<f64>,
    pub cell_temp_c: Option<f64>,
    // ota
    pub campaign_id: Option<String>,
    pub target_version: Option<String>,
    pub status: Option<String>,
    // diag
    pub dtc_code: Option<String>,
    pub severity: Option<i32>,
    pub ecu: Option<String>,
    // hvac
    pub cabin_temp_c: Option<f64>,
    pub outside_temp_c: Option<f64>,
    pub hvac_kw: Option<f64>,
}

/// The fields every job requires, validated.
#[derive(Debug, Clone, PartialEq)]
pub struct Envelope<'a> {
    pub event_id: &'a str,
    pub vin: &'a str,
    pub event_type: &'a str,
    pub event_ts: i64,
    pub ingest_ts: i64,
    pub lat: f64,
    pub lon: f64,
}

impl RawEvent {
    /// Returns the envelope if every envelope field is present.
    pub fn envelope(&self) -> Option<Envelope<'_>> {
        Some(Envelope {
            event_id: self.event_id.as_deref()?,
            vin: self.vin.as_deref()?,
            event_type: self.event_type.as_deref()?,
            event_ts: self.event_ts?,
            ingest_ts: self.ingest_ts?,
            lat: self.lat?,
            lon: self.lon?,
        })
    }

    /// Returns the envelope if this is a complete event of `event_type`.
    pub fn envelope_of_type(&self, event_type: &str) -> Option<Envelope<'_>> {
        self.envelope().filter(|e| e.event_type == event_type)
    }
}

/// Parses one JSON line. Broken lines (blank, invalid JSON, wrong field types) yield `None`.
pub fn parse_line(line: &str) -> Option<RawEvent> {
    if line.trim().is_empty() {
        return None;
    }
    serde_json::from_str(line).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = r#"{"event_id":"e1","vin":"V1","event_type":"charging","event_ts":1000,"ingest_ts":2000,"lat":37.1,"lon":-122.2,"session_id":"s1","energy_kwh":1.5}"#;

    #[test]
    fn parses_complete_event() {
        let e = parse_line(OK).expect("valid line");
        let env = e.envelope().expect("complete envelope");
        assert_eq!(env.vin, "V1");
        assert_eq!(e.energy_kwh, Some(1.5));
    }

    #[test]
    fn rejects_broken_lines() {
        assert!(parse_line("").is_none());
        assert!(parse_line("   ").is_none());
        assert!(parse_line("not json").is_none());
        assert!(parse_line(&OK[..40]).is_none());
        assert!(parse_line(&OK.replace("1.5", "\"n/a\"")).is_none());
        assert!(parse_line(&OK.replace("1000", "\"2026-11-01T00:00:00Z\"")).is_none());
    }

    #[test]
    fn rejects_wrongly_typed_hvac_fields() {
        let hvac = r#"{"event_id":"h1","vin":"V1","event_type":"hvac","event_ts":1,"ingest_ts":1,"lat":1.0,"lon":1.0,"cabin_temp_c":21.5,"outside_temp_c":-3.0,"hvac_kw":2.5}"#;
        assert_eq!(parse_line(hvac).expect("valid line").hvac_kw, Some(2.5));
        assert!(parse_line(&hvac.replace("2.5", "\"n/a\"")).is_none());
    }

    #[test]
    fn missing_or_null_envelope_fields_are_incomplete() {
        let missing = parse_line(
            r#"{"event_id":"e1","event_type":"charging","event_ts":1,"ingest_ts":1,"lat":1.0,"lon":1.0}"#,
        );
        assert!(missing.expect("valid json").envelope().is_none());
        let null_vin = parse_line(&OK.replace("\"V1\"", "null")).expect("valid json");
        assert!(null_vin.envelope().is_none());
    }

    #[test]
    fn integer_coordinates_are_accepted() {
        let e = parse_line(&OK.replace("37.1", "37")).expect("valid line");
        assert_eq!(e.lat, Some(37.0));
    }
}
