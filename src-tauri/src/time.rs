//! Timestamps. GitHub sends ISO 8601 strings; comparisons use milliseconds since the epoch.

use chrono::{DateTime, SecondsFormat, Utc};

/// Milliseconds for an ISO 8601 time, or 0 when it's missing or invalid.
pub fn ms(iso: &str) -> i64 {
    DateTime::parse_from_rfc3339(iso)
        .map(|d| d.timestamp_millis())
        .unwrap_or(0)
}

pub fn ms_opt(iso: Option<&str>) -> i64 {
    iso.map(ms).unwrap_or(0)
}

pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn iso_from_ms(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .unwrap_or_default()
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}
