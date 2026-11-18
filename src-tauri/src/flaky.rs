//! Flaky checks: a check that failed and then passed on the same commit, usually after someone
//! ran it again. Counts are kept per repository and check name for 30 days.

use crate::model::Pr;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const KEEP_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// What a PR's checks did on its latest commit.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Seen {
    pub head_oid: String,
    /// Checks that failed on this commit.
    pub failed: BTreeSet<String>,
    /// Checks already counted as flaky on this commit, so each counts once.
    pub counted: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Flaky {
    pub count: i64,
    /// When it last passed after failing, in milliseconds.
    pub last_at: i64,
}

pub fn key(repo: &str, check: &str) -> String {
    format!("{repo}|{check}")
}

/// Updates the flaky counts from this check's results and returns what to remember for next time.
pub fn track(prev: &BTreeMap<String, Seen>, flaky: &mut BTreeMap<String, Flaky>, prs: &[Pr], now: i64) -> BTreeMap<String, Seen> {
    let mut next = BTreeMap::new();
    for pr in prs {
        let Some(head) = pr.head_oid.clone() else { continue };
        let mut seen = prev.get(&pr.id).filter(|s| s.head_oid == head).cloned().unwrap_or(Seen { head_oid: head, ..Default::default() });
        for (name, state) in &pr.check_states {
            match state.as_str() {
                "FAILURE" => {
                    seen.failed.insert(name.clone());
                }
                "SUCCESS" if seen.failed.contains(name) && !seen.counted.contains(name) => {
                    seen.counted.insert(name.clone());
                    let f = flaky.entry(key(&pr.repo, name)).or_default();
                    f.count += 1;
                    f.last_at = now;
                }
                _ => {}
            }
        }
        next.insert(pr.id.clone(), seen);
    }
    flaky.retain(|_, f| now - f.last_at < KEEP_MS);
    next
}

/// Marks each failed check with how often it has been flaky.
pub fn apply(prs: &mut [Pr], flaky: &BTreeMap<String, Flaky>) {
    for pr in prs {
        let repo = pr.repo.clone();
        for c in &mut pr.failed_checks {
            c.flaky = flaky.get(&key(&repo, &c.name)).map_or(0, |f| f.count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FailedCheck;

    fn pr(head: &str, states: &[(&str, &str)]) -> Pr {
        Pr {
            id: "P1".into(),
            repo: "o/r".into(),
            head_oid: Some(head.into()),
            check_states: states.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn fail_then_pass_on_the_same_commit_counts_once() {
        let mut flaky = BTreeMap::new();
        let s1 = track(&BTreeMap::new(), &mut flaky, &[pr("a", &[("build", "FAILURE")])], 1);
        let s2 = track(&s1, &mut flaky, &[pr("a", &[("build", "PENDING")])], 2);
        let s3 = track(&s2, &mut flaky, &[pr("a", &[("build", "SUCCESS")])], 3);
        let _ = track(&s3, &mut flaky, &[pr("a", &[("build", "SUCCESS")])], 4);
        assert_eq!(flaky[&key("o/r", "build")], Flaky { count: 1, last_at: 3 });
    }

    #[test]
    fn a_new_commit_starts_over() {
        let mut flaky = BTreeMap::new();
        let s1 = track(&BTreeMap::new(), &mut flaky, &[pr("a", &[("build", "FAILURE")])], 1);
        let _ = track(&s1, &mut flaky, &[pr("b", &[("build", "SUCCESS")])], 2);
        assert!(flaky.is_empty());
    }

    #[test]
    fn old_counts_expire_and_apply_marks_checks() {
        let mut flaky = BTreeMap::from([(key("o/r", "build"), Flaky { count: 2, last_at: 0 }), (key("o/r", "old"), Flaky { count: 1, last_at: -KEEP_MS })]);
        let _ = track(&BTreeMap::new(), &mut flaky, &[], 1);
        assert_eq!(flaky.len(), 1);
        let mut prs = vec![Pr { repo: "o/r".into(), failed_checks: vec![FailedCheck { name: "build".into(), ..Default::default() }], ..Default::default() }];
        apply(&mut prs, &flaky);
        assert_eq!(prs[0].failed_checks[0].flaky, 2);
    }
}
