//! The Merged list: your PRs merged in the last 1 to 7 days, newest first.

use crate::model::MergedPr;
use crate::time::ms;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Combines the saved list with newly found merges, without duplicates, and drops entries
/// merged more than `days` ago. Newer information about the same PR replaces older.
pub fn combine(existing: &[MergedPr], incoming: Vec<MergedPr>, days: i64, now: i64) -> Vec<MergedPr> {
    let mut out: Vec<MergedPr> = Vec::new();
    for m in incoming.into_iter().chain(existing.iter().cloned()) {
        if !out.iter().any(|x| x.id == m.id) {
            out.push(m);
        }
    }
    prune(out, days, now)
}

/// Keeps entries merged within the last `days`, newest first.
pub fn prune(list: Vec<MergedPr>, days: i64, now: i64) -> Vec<MergedPr> {
    let cutoff = now - days.clamp(1, 7) * DAY_MS;
    let mut out: Vec<MergedPr> = list.into_iter().filter(|m| ms(&m.merged_at) >= cutoff).collect();
    out.sort_by(|a, b| b.merged_at.cmp(&a.merged_at));
    out
}

/// The first day a merge search needs to cover, as YYYY-MM-DD in UTC.
pub fn search_since(days: i64, now: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(now - days.clamp(1, 7) * DAY_MS)
        .unwrap_or_default()
        .format("%Y-%m-%d")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, at: &str, title: &str) -> MergedPr {
        MergedPr { id: id.into(), merged_at: at.into(), title: title.into(), ..Default::default() }
    }

    #[test]
    fn keeps_the_window_newest_first_without_duplicates() {
        let now = ms("2026-11-18T12:00:00Z");
        let saved = vec![m("a", "2026-11-18T08:00:00Z", "old title"), m("b", "2026-11-16T12:00:00Z", "two days ago")];
        let found = vec![m("a", "2026-11-18T08:00:00Z", "new title"), m("c", "2026-11-18T11:00:00Z", "just now")];
        let one_day = combine(&saved, found.clone(), 1, now);
        assert_eq!(one_day.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["c", "a"]);
        assert_eq!(one_day[1].title, "new title");
        // Extended to 3 days, the older merge stays.
        assert_eq!(combine(&saved, found, 3, now).len(), 3);
    }

    #[test]
    fn days_are_limited_to_one_through_seven() {
        let now = ms("2026-11-18T12:00:00Z");
        let list = vec![m("a", "2026-11-01T12:00:00Z", "")];
        assert!(prune(list.clone(), 30, now).is_empty()); // Capped at 7 days.
        assert_eq!(search_since(0, now), "2026-11-17"); // At least 1 day.
        assert_eq!(search_since(7, now), "2026-11-11");
    }
}
