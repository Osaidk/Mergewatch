//! Quiet hours: when to hold notifications.

use crate::settings::QuietHours;
use chrono::{Datelike, NaiveDateTime, Timelike, Weekday};

/// Parses "HH:MM" into minutes after midnight.
pub fn to_minutes(hhmm: &str) -> Option<u32> {
    let (h, m) = hhmm.split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Whether a local time falls in quiet hours. A start later than the end wraps past midnight.
/// The weekends option makes Saturday and Sunday quiet all day.
pub fn in_quiet_hours(local: NaiveDateTime, cfg: &QuietHours) -> bool {
    if !cfg.enabled {
        return false;
    }
    if cfg.weekends && matches!(local.weekday(), Weekday::Sat | Weekday::Sun) {
        return true;
    }
    let (Some(start), Some(end)) = (to_minutes(&cfg.start), to_minutes(&cfg.end)) else { return false };
    if start == end {
        return false;
    }
    let now = local.hour() * 60 + local.minute();
    if start < end { now >= start && now < end } else { now >= start || now < end }
}

/// Quiet hours at this moment, in the computer's time zone.
pub fn quiet_now(cfg: &QuietHours) -> bool {
    in_quiet_hours(chrono::Local::now().naive_local(), cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }
    fn cfg(start: &str, end: &str, weekends: bool) -> QuietHours {
        QuietHours { enabled: true, start: start.into(), end: end.into(), weekends }
    }

    #[test]
    fn parses_times() {
        assert_eq!(to_minutes("08:30"), Some(510));
        assert_eq!(to_minutes("24:00"), None);
        assert_eq!(to_minutes("nope"), None);
    }

    #[test]
    fn overnight_window_wraps_past_midnight() {
        let c = cfg("18:00", "08:00", false);
        // 2026-11-18 is a Wednesday.
        assert!(in_quiet_hours(at("2026-11-18 22:00"), &c));
        assert!(in_quiet_hours(at("2026-11-18 07:59"), &c));
        assert!(!in_quiet_hours(at("2026-11-18 08:00"), &c));
        assert!(!in_quiet_hours(at("2026-11-18 12:00"), &c));
    }

    #[test]
    fn weekends_and_disabled() {
        assert!(in_quiet_hours(at("2026-11-21 12:00"), &cfg("18:00", "08:00", true)));
        assert!(!in_quiet_hours(at("2026-11-21 12:00"), &cfg("18:00", "08:00", false)));
        let off = QuietHours { enabled: false, ..cfg("00:00", "23:59", true) };
        assert!(!in_quiet_hours(at("2026-11-21 12:00"), &off));
    }
}
