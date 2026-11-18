//! Per-PR flags computed from poll data: your turn, last activity, stale, ready to merge, and
//! who to ask for another review. A port of the Electron app's status.js.

use crate::diff::is_bot;
use crate::model::{Pr, ReReview, Review};
use crate::time::{iso_from_ms, ms, ms_opt};
use std::collections::BTreeMap;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Review states that ask the author to respond. An approval needs no reply.
fn needs_reply(state: &str) -> bool {
    state == "COMMENTED" || state == "CHANGES_REQUESTED"
}

/// Whether the next move on a PR is yours. On your PR: someone else commented or requested
/// changes after your last comment, review, or commit. On a PR that requests your review: always.
/// Returns (your turn, when the other person's activity happened).
pub fn your_turn(pr: &Pr, viewer: &str, ignore_bots: bool) -> (bool, Option<String>) {
    if pr.relation == "review-requested" {
        return (true, Some(pr.updated_at.clone()));
    }
    let me = viewer.to_lowercase();
    let mine = |login: &str| login.to_lowercase() == me;
    let skip = |login: &str| mine(login) || (ignore_bots && is_bot(login));

    let mut last_mine = ms_opt(pr.last_commit_at.as_deref());
    // Each other person's latest action. A later approval settles that person's earlier comments.
    let mut latest: BTreeMap<String, (i64, bool)> = BTreeMap::new();
    let mut note = |login: &str, t: i64, reply: bool| {
        let key = login.to_lowercase();
        match latest.get(&key) {
            Some((prev, _)) if t < *prev => {}
            _ => {
                latest.insert(key, (t, reply));
            }
        }
    };
    for c in &pr.comments {
        let t = ms(&c.created_at);
        if mine(&c.author) {
            last_mine = last_mine.max(t);
        } else if !skip(&c.author) {
            note(&c.author, t, true);
        }
    }
    for r in &pr.reviews {
        let t = ms_opt(r.submitted_at.as_deref());
        if mine(&r.author) {
            last_mine = last_mine.max(t);
        } else if !skip(&r.author) && r.state != "PENDING" {
            note(&r.author, t, needs_reply(&r.state));
        }
    }
    let last_other = latest.values().filter(|(_, reply)| *reply).map(|(t, _)| *t).max().unwrap_or(0);
    let turn = last_other > last_mine;
    (turn, turn.then(|| iso_from_ms(last_other)))
}

/// Latest activity by a person: a comment, a review, the last commit, or opening the PR.
pub fn last_activity(pr: &Pr) -> i64 {
    let mut t = ms(&pr.created_at).max(ms_opt(pr.last_commit_at.as_deref()));
    for c in &pr.comments {
        if !is_bot(&c.author) {
            t = t.max(ms(&c.created_at));
        }
    }
    for r in &pr.reviews {
        if !is_bot(&r.author) {
            t = t.max(ms_opt(r.submitted_at.as_deref()));
        }
    }
    t
}

/// Stale: no activity for stale_days or more. Drafts are never stale. 0 turns it off.
pub fn is_stale(pr: &Pr, stale_days: i64, now: i64) -> bool {
    if stale_days <= 0 || pr.is_draft {
        return false;
    }
    now - last_activity(pr) >= stale_days * DAY_MS
}

/// Each person's latest submitted review, skipping you.
fn latest_reviews<'a>(pr: &'a Pr, viewer: &str) -> BTreeMap<&'a str, &'a Review> {
    let me = viewer.to_lowercase();
    let mut latest: BTreeMap<&str, &Review> = BTreeMap::new();
    for r in &pr.reviews {
        if r.state == "PENDING" || r.author.to_lowercase() == me {
            continue;
        }
        let newer = latest
            .get(r.author.as_str())
            .map(|prev| ms_opt(r.submitted_at.as_deref()) >= ms_opt(prev.submitted_at.as_deref()))
            .unwrap_or(true);
        if newer {
            latest.insert(r.author.as_str(), r);
        }
    }
    latest
}

/// Your PR, not a draft, approved, checks passing (or none), and no conflicts. When the branch
/// rules require no review, one approval and no open change requests count.
pub fn is_ready_to_merge(pr: &Pr, viewer: &str) -> bool {
    if pr.relation != "author" || pr.is_draft || pr.mergeable != "MERGEABLE" {
        return false;
    }
    if pr.ci_state.as_deref().is_some_and(|s| s != "SUCCESS") {
        return false;
    }
    if let Some(decision) = &pr.review_decision {
        return decision == "APPROVED";
    }
    let states: Vec<&str> = latest_reviews(pr, viewer).values().map(|r| r.state.as_str()).collect();
    states.contains(&"APPROVED") && !states.contains(&"CHANGES_REQUESTED")
}

/// People to ask for another review after you pushed: their latest review requested changes or
/// left comments before your last commit, and they aren't already requested.
pub fn re_review_candidates(pr: &Pr, viewer: &str) -> Vec<ReReview> {
    let Some(last_commit) = pr.last_commit_at.as_deref() else { return Vec::new() };
    if pr.relation != "author" {
        return Vec::new();
    }
    let requested: Vec<String> = pr.requested_reviewers.iter().map(|x| x.to_lowercase()).collect();
    let mut out = Vec::new();
    for (login, r) in latest_reviews(pr, viewer) {
        if is_bot(login) || requested.contains(&login.to_lowercase()) {
            continue;
        }
        if !needs_reply(&r.state) || ms_opt(r.submitted_at.as_deref()) >= ms(last_commit) {
            continue;
        }
        if let Some(id) = pr.user_ids.get(login) {
            out.push(ReReview { login: login.to_string(), id: id.clone() });
        }
    }
    out
}

/// Adds the flags above to each PR.
pub fn annotate(prs: Vec<Pr>, viewer: &str, ignore_bots: bool, stale_days: i64, now: i64) -> Vec<Pr> {
    prs.into_iter()
        .map(|mut pr| {
            let (turn, since) = your_turn(&pr, viewer, ignore_bots);
            pr.your_turn = turn;
            pr.your_turn_since = since;
            pr.last_activity_at = Some(iso_from_ms(last_activity(&pr)));
            pr.stale = is_stale(&pr, stale_days, now);
            pr.ready_to_merge = is_ready_to_merge(&pr, viewer);
            pr.re_review = re_review_candidates(&pr, viewer);
            pr
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Comment;

    fn pr() -> Pr {
        Pr { relation: "author".into(), last_commit_at: Some("2026-11-17T10:00:00Z".into()), ..Default::default() }
    }
    fn review(author: &str, state: &str, at: &str) -> Review {
        Review { author: author.into(), state: state.into(), submitted_at: Some(at.into()), ..Default::default() }
    }
    fn comment(author: &str, at: &str) -> Comment {
        Comment { author: author.into(), created_at: at.into(), ..Default::default() }
    }

    #[test]
    fn change_request_after_your_commit_is_your_turn() {
        let p = Pr { reviews: vec![review("rh", "CHANGES_REQUESTED", "2026-11-17T12:00:00Z")], ..pr() };
        let (turn, since) = your_turn(&p, "me", true);
        assert!(turn);
        assert_eq!(since.as_deref(), Some("2026-11-17T12:00:00.000Z"));
    }

    #[test]
    fn replying_or_pushing_hands_the_turn_back() {
        let r = review("rh", "COMMENTED", "2026-11-17T12:00:00Z");
        let reply = Pr { reviews: vec![r.clone(), review("ME", "COMMENTED", "2026-11-17T13:00:00Z")], ..pr() };
        assert!(!your_turn(&reply, "me", true).0);
        let commented = Pr { reviews: vec![r.clone()], comments: vec![comment("me", "2026-11-17T13:00:00Z")], ..pr() };
        assert!(!your_turn(&commented, "me", true).0);
        let pushed = Pr { reviews: vec![r], last_commit_at: Some("2026-11-17T14:00:00Z".into()), ..pr() };
        assert!(!your_turn(&pushed, "me", true).0);
    }

    #[test]
    fn approvals_and_bots_are_not_your_turn_but_people_are() {
        assert!(!your_turn(&Pr { reviews: vec![review("rh", "APPROVED", "2026-11-17T12:00:00Z")], ..pr() }, "me", true).0);
        assert!(!your_turn(&Pr { comments: vec![comment("github-actions", "2026-11-17T12:00:00Z")], ..pr() }, "me", true).0);
        assert!(your_turn(&Pr { comments: vec![comment("amy", "2026-11-17T12:00:00Z")], ..pr() }, "me", true).0);
    }

    #[test]
    fn a_later_approval_settles_earlier_comments() {
        let reviews = vec![review("rh", "COMMENTED", "2026-11-17T12:00:00Z"), review("rh", "APPROVED", "2026-11-17T12:05:00Z")];
        assert!(!your_turn(&Pr { reviews: reviews.clone(), ..pr() }, "me", true).0);
        let mut with_other = reviews;
        with_other.push(review("bc", "CHANGES_REQUESTED", "2026-11-17T11:00:00Z"));
        assert!(your_turn(&Pr { reviews: with_other, ..pr() }, "me", true).0);
    }

    #[test]
    fn stale_after_the_set_days() {
        let now = ms("2026-11-20T12:00:00Z");
        let base = Pr { created_at: "2026-11-10T00:00:00Z".into(), last_commit_at: Some("2026-11-16T12:00:00Z".into()), ..pr() };
        assert!(is_stale(&base, 3, now));
        assert!(!is_stale(&base, 5, now));
        assert!(!is_stale(&base, 0, now));
        assert!(!is_stale(&Pr { is_draft: true, ..base.clone() }, 3, now));
        assert!(is_stale(&Pr { comments: vec![comment("github-actions", "2026-11-20T00:00:00Z")], ..base.clone() }, 3, now));
        assert!(!is_stale(&Pr { comments: vec![comment("amy", "2026-11-20T00:00:00Z")], ..base }, 3, now));
    }

    #[test]
    fn review_requests_are_always_your_turn() {
        assert!(your_turn(&Pr { relation: "review-requested".into(), ..pr() }, "me", true).0);
    }

    #[test]
    fn ready_to_merge_rules() {
        let ready = Pr { review_decision: Some("APPROVED".into()), ci_state: Some("SUCCESS".into()), mergeable: "MERGEABLE".into(), ..pr() };
        assert!(is_ready_to_merge(&ready, "me"));
        assert!(is_ready_to_merge(&Pr { ci_state: None, ..ready.clone() }, "me"));
        assert!(!is_ready_to_merge(&Pr { ci_state: Some("FAILURE".into()), ..ready.clone() }, "me"));
        assert!(!is_ready_to_merge(&Pr { mergeable: "CONFLICTING".into(), ..ready.clone() }, "me"));
        assert!(!is_ready_to_merge(&Pr { is_draft: true, ..ready.clone() }, "me"));
        assert!(!is_ready_to_merge(&Pr { review_decision: Some("REVIEW_REQUIRED".into()), ..ready.clone() }, "me"));
        // No required reviews: one approval and no open change request.
        let open = Pr { review_decision: None, ..ready };
        assert!(!is_ready_to_merge(&open, "me"));
        let approve = review("rh", "APPROVED", "2026-11-17T12:00:00Z");
        assert!(is_ready_to_merge(&Pr { reviews: vec![approve.clone()], ..open.clone() }, "me"));
        let changes = review("bc", "CHANGES_REQUESTED", "2026-11-17T12:00:00Z");
        assert!(!is_ready_to_merge(&Pr { reviews: vec![approve, changes], ..open }, "me"));
    }

    #[test]
    fn ask_again_lists_reviewers_before_your_last_push() {
        let base = Pr {
            last_commit_at: Some("2026-11-17T15:00:00Z".into()),
            user_ids: [("rh", "U_rh"), ("bc", "U_bc"), ("amy", "U_amy"), ("zed", "U_zed")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            reviews: vec![
                review("rh", "CHANGES_REQUESTED", "2026-11-17T12:00:00Z"),
                review("bc", "COMMENTED", "2026-11-17T13:00:00Z"),
                review("amy", "APPROVED", "2026-11-17T13:00:00Z"),
                review("zed", "COMMENTED", "2026-11-17T16:00:00Z"),
                review("github-actions", "COMMENTED", "2026-11-17T12:00:00Z"),
            ],
            ..pr()
        };
        let mut logins: Vec<String> = re_review_candidates(&base, "me").into_iter().map(|r| r.login).collect();
        logins.sort();
        assert_eq!(logins, vec!["bc", "rh"]);
        let requested = Pr { requested_reviewers: vec!["rh".into()], ..base.clone() };
        assert_eq!(re_review_candidates(&requested, "me").iter().map(|r| r.login.as_str()).collect::<Vec<_>>(), vec!["bc"]);
        assert!(re_review_candidates(&Pr { relation: "review-requested".into(), ..base }, "me").is_empty());
    }
}
