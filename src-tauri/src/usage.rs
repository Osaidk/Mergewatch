//! Counts requests to GitHub by purpose, for Settings > Usage. Counts live in memory: the last
//! 24 hours in detail, plus a total since the app started.

use crate::time::{iso_from_ms, now_ms};
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::sync::{LazyLock, Mutex};

const HOUR_MS: i64 = 60 * 60 * 1000;
const KEEP_MS: i64 = 24 * HOUR_MS;
pub const PURPOSES: [&str; 6] = ["check", "analytics", "branches", "action", "test", "other"];

pub struct Usage {
    started_at: i64,
    total: u64,
    log: VecDeque<(i64, &'static str)>,
}

impl Usage {
    pub fn new(now: i64) -> Self {
        Usage { started_at: now, total: 0, log: VecDeque::new() }
    }

    fn prune(&mut self, now: i64) {
        while self.log.front().is_some_and(|(at, _)| *at < now - KEEP_MS) {
            self.log.pop_front();
        }
    }

    pub fn record(&mut self, purpose: &str, at: i64) {
        let purpose = PURPOSES.iter().copied().find(|p| *p == purpose).unwrap_or("other");
        self.total += 1;
        self.log.push_back((at, purpose));
        self.prune(at);
    }

    fn count<'a>(entries: impl Iterator<Item = &'a (i64, &'static str)>) -> Value {
        let mut out = Map::new();
        let mut total = 0;
        for p in PURPOSES {
            out.insert(p.to_string(), json!(0));
        }
        for (_, p) in entries {
            total += 1;
            let n = out[*p].as_i64().unwrap_or(0) + 1;
            out.insert(p.to_string(), json!(n));
        }
        out.insert("total".into(), json!(total));
        Value::Object(out)
    }

    /// Counts for the last hour and the last 24 hours, and the total since the app started.
    pub fn summary(&mut self, now: i64) -> Value {
        self.prune(now);
        json!({
            "startedAt": iso_from_ms(self.started_at),
            "sinceStart": self.total,
            "lastHour": Self::count(self.log.iter().filter(|(at, _)| *at > now - HOUR_MS)),
            "lastDay": Self::count(self.log.iter()),
        })
    }
}

pub static USAGE: LazyLock<Mutex<Usage>> = LazyLock::new(|| Mutex::new(Usage::new(now_ms())));

pub fn record(purpose: &str) {
    if let Ok(mut u) = USAGE.lock() {
        u.record(purpose, now_ms());
    }
}

pub fn summary() -> Value {
    USAGE.lock().map(|mut u| u.summary(now_ms())).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_by_purpose_for_the_hour_and_day() {
        let now = 1_000_000_000_000;
        let mut u = Usage::new(now);
        u.record("check", now - 2 * HOUR_MS);
        u.record("analytics", now - 2 * HOUR_MS);
        u.record("check", now - 10 * 60 * 1000);
        u.record("test", now - 60 * 1000);
        u.record("something-new", now);
        let s = u.summary(now);
        assert_eq!(s["sinceStart"], 5);
        assert_eq!(s["lastHour"], json!({ "total": 3, "check": 1, "analytics": 0, "branches": 0, "action": 0, "test": 1, "other": 1 }));
        assert_eq!(s["lastDay"]["total"], 5);
    }

    #[test]
    fn drops_entries_older_than_a_day() {
        let now = 1_000_000_000_000;
        let mut u = Usage::new(now);
        u.record("check", now);
        u.record("check", now + 25 * HOUR_MS);
        let s = u.summary(now + 25 * HOUR_MS);
        assert_eq!(s["sinceStart"], 2);
        assert_eq!(s["lastDay"]["total"], 1);
    }
}
