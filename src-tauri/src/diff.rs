//! Compares two polls and turns new activity into events, then groups them by person and PR.
//! Pure functions, tested without the network.

use crate::model::{Event, Pr, Review, Snapshot};
use crate::settings::Notify;
use crate::time::{ms, now_iso};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

/// Accounts such as dependabot[bot] and github-actions.
pub fn is_bot(login: &str) -> bool {
    let l = login.to_lowercase();
    l.ends_with("[bot]")
        || l == "github-actions"
        || l.ends_with("-bot")
        || l.starts_with("dependabot")
        || l.starts_with("renovate")
}

/// The most important kind decides a grouped event's type, icon, and link.
pub const PRIORITY: [&str; 11] = [
    "review_requested",
    "changes_requested",
    "approved",
    "ready_to_merge",
    "review_comment",
    "comment",
    "ci_failed",
    "conflict",
    "stale",
    "merged",
    "closed",
];

const DECISIONS: [&str; 2] = ["approved", "changes_requested"];

fn is_failed(state: Option<&str>) -> bool {
    matches!(state, Some("FAILURE") | Some("ERROR"))
}

fn review_event(state: &str) -> Option<&'static str> {
    match state {
        "APPROVED" => Some("approved"),
        "CHANGES_REQUESTED" => Some("changes_requested"),
        "COMMENTED" => Some("review_comment"),
        _ => None,
    }
}

/// What to store for one PR. GitHub reports mergeable as UNKNOWN while it rechecks, so UNKNOWN
/// keeps the last known conflict state.
pub fn snapshot_of(pr: &Pr, old: Option<&Snapshot>) -> Snapshot {
    let conflict = match pr.mergeable.as_str() {
        "CONFLICTING" => true,
        "MERGEABLE" => false,
        _ => old.map(|o| o.conflict).unwrap_or(false),
    };
    Snapshot {
        title: pr.title.clone(),
        url: pr.url.clone(),
        repo: pr.repo.clone(),
        number: pr.number,
        comments: pr.comments.iter().map(|c| c.id.clone()).collect(),
        reviews: pr.reviews.iter().map(|r| r.id.clone()).collect(),
        head_oid: pr.head_oid.clone(),
        ci_state: pr.ci_state.clone(),
        conflict,
        stale: pr.stale,
        relation: Some(pr.relation.clone()),
        ready: Some(pr.ready_to_merge),
    }
}

/// "Alice asked for your review": who asked you, or the author when GitHub doesn't say.
fn review_request(pr: &Pr, viewer: &str, ignore_bots: bool) -> Event {
    let asked = pr.requested_by.iter().find(|(who, _)| who.eq_ignore_ascii_case(viewer));
    let actor = asked.map(|(_, by)| by.as_str()).filter(|by| !by.eq_ignore_ascii_case(viewer) && !(ignore_bots && is_bot(by))).unwrap_or(pr.author.as_str());
    let at = asked.and_then(|(who, _)| pr.requested_at.get(who)).cloned().unwrap_or_else(now_iso);
    make_event(pr, "review_requested", Some(actor), None, &at, 1, None)
}

fn make_event(pr: &Pr, kind: &str, actor: Option<&str>, url: Option<&str>, at: &str, count: i64, id: Option<&str>) -> Event {
    let mut e = Event {
        kind: kind.to_string(),
        pr_id: pr.id.clone(),
        repo: pr.repo.clone(),
        number: Some(pr.number),
        title: pr.title.clone(),
        actor: actor.map(str::to_string),
        url: Some(url.unwrap_or(&pr.url).to_string()),
        at: at.to_string(),
        counts: BTreeMap::from([(kind.to_string(), count)]),
        ..Default::default()
    };
    if let Some(id) = id {
        e.ids = vec![id.to_string()];
    }
    if DECISIONS.contains(&kind) {
        e.decision_at = BTreeMap::from([(kind.to_string(), at.to_string())]);
    }
    e
}

/// The start of a comment for Activity, or None when it has no text.
fn excerpt(body: &str) -> Option<String> {
    let text = crate::github::shorten(body, EXCERPT_CHARS);
    (!text.is_empty()).then_some(text)
}

/// How much of a comment Activity shows. A notification shows less: see `quote`.
pub const EXCERPT_CHARS: usize = 280;
const QUOTE_CHARS: usize = 160;

/// The text a review added: its summary, or else its first inline comment, such as a reply in a
/// review thread.
fn review_text(pr: &Pr, r: &Review) -> Option<String> {
    excerpt(&r.body).or_else(|| {
        pr.threads
            .iter()
            .flat_map(|t| &t.comments)
            .find(|c| c.review_id.as_deref() == Some(r.id.as_str()))
            .and_then(|c| excerpt(&c.body))
    })
}

pub struct Computed {
    pub events: Vec<Event>,
    pub snapshot: BTreeMap<String, Snapshot>,
    /// PRs that left the open list; the caller checks whether they merged or closed.
    pub gone_ids: Vec<String>,
}

/// Compares the previous snapshot with the current PR list. Events aren't grouped yet.
/// - No previous snapshot means the first run: no events, only seeding.
/// - A PR new to the list is seeded without events.
/// - Your own comments and reviews never produce events.
pub fn compute_events(prev: Option<&BTreeMap<String, Snapshot>>, prs: &[Pr], viewer: &str, ignore_bots: bool) -> Computed {
    let mut events = Vec::new();
    let mut snapshot = BTreeMap::new();
    let me = viewer.to_lowercase();
    let skip = |login: &str| login.to_lowercase() == me || (ignore_bots && is_bot(login));

    for pr in prs {
        let old = prev.and_then(|p| p.get(&pr.id));
        let snap = snapshot_of(pr, old);
        let requested = pr.relation == "review-requested";
        let Some(old) = old else {
            // A PR new to the list has no history yet, except a new request for your review.
            if prev.is_some() && requested {
                events.push(review_request(pr, viewer, ignore_bots));
            }
            snapshot.insert(pr.id.clone(), snap);
            continue;
        };
        // Asked again after you reviewed.
        if requested && old.relation.as_deref().is_some_and(|r| r != "review-requested") {
            events.push(review_request(pr, viewer, ignore_bots));
        }
        if pr.ready_to_merge && old.ready == Some(false) {
            events.push(make_event(pr, "ready_to_merge", None, None, &now_iso(), 1, None));
        }
        // Checks failed on a commit they hadn't already failed on.
        if is_failed(pr.ci_state.as_deref())
            && !(is_failed(old.ci_state.as_deref()) && old.head_oid == pr.head_oid)
        {
            let url = format!("{}/checks", pr.url);
            events.push(make_event(pr, "ci_failed", None, Some(&url), &now_iso(), 1, None));
        }
        if snap.conflict && !old.conflict {
            events.push(make_event(pr, "conflict", None, None, &now_iso(), 1, None));
        }
        if pr.stale && !old.stale {
            events.push(make_event(pr, "stale", None, None, &now_iso(), 1, None));
        }
        let seen_comments: HashSet<&str> = old.comments.iter().map(String::as_str).collect();
        let seen_reviews: HashSet<&str> = old.reviews.iter().map(String::as_str).collect();
        for c in &pr.comments {
            if seen_comments.contains(c.id.as_str()) || skip(&c.author) {
                continue;
            }
            let mut e = make_event(pr, "comment", Some(&c.author), c.url.as_deref(), &c.created_at, 1, Some(&c.id));
            e.excerpt = excerpt(&c.body);
            events.push(e);
        }
        for r in &pr.reviews {
            let Some(kind) = review_event(&r.state) else { continue };
            if seen_reviews.contains(r.id.as_str()) || skip(&r.author) {
                continue;
            }
            // Each reply in a review thread is its own COMMENTED review. Count its inline
            // comments, so two replies read as "2 review comments".
            let count = if kind == "review_comment" { r.comment_count.max(1) } else { 1 };
            let at = r.submitted_at.clone().unwrap_or_default();
            let mut e = make_event(pr, kind, Some(&r.author), r.url.as_deref(), &at, count, Some(&r.id));
            e.excerpt = review_text(pr, r);
            events.push(e);
        }
        snapshot.insert(pr.id.clone(), snap);
    }

    let gone_ids = prev
        .map(|p| p.keys().filter(|id| !snapshot.contains_key(*id)).cloned().collect())
        .unwrap_or_default();
    Computed { events, snapshot, gone_ids }
}

/// Turns merged or closed PRs (GraphQL nodes) into events.
pub fn closed_events(states: &[Value], prev: Option<&BTreeMap<String, Snapshot>>) -> Vec<Event> {
    let mut out = Vec::new();
    for s in states {
        let state = s["state"].as_str().unwrap_or("");
        let merged = s["merged"].as_bool().unwrap_or(false);
        if !(state == "MERGED" || state == "CLOSED" || merged) {
            continue;
        }
        let kind = if merged || state == "MERGED" { "merged" } else { "closed" };
        let id = s["id"].as_str().unwrap_or("").to_string();
        let old = prev.and_then(|p| p.get(&id));
        let pick = |v: Option<&str>, fallback: Option<&String>| {
            v.filter(|x| !x.is_empty()).map(str::to_string).or_else(|| fallback.cloned()).unwrap_or_default()
        };
        out.push(Event {
            kind: kind.to_string(),
            repo: pick(s["repository"]["nameWithOwner"].as_str(), old.map(|o| &o.repo)),
            number: s["number"].as_i64().or(old.map(|o| o.number)),
            title: pick(s["title"].as_str(), old.map(|o| &o.title)),
            url: Some(pick(s["url"].as_str(), old.map(|o| &o.url))),
            pr_id: id,
            actor: None,
            at: now_iso(),
            counts: BTreeMap::from([(kind.to_string(), 1)]),
            ..Default::default()
        });
    }
    out
}

fn later(a: &str, b: &str) -> String {
    if a >= b { a.to_string() } else { b.to_string() }
}

/// Combines two events from the same person on the same PR.
pub fn combine(a: &Event, b: &Event) -> Event {
    // b repeats items a already holds: nothing new to add.
    if !b.ids.is_empty() && !a.ids.is_empty() && b.ids.iter().all(|id| a.ids.contains(id)) {
        return a.clone();
    }
    let a_counts = a.counts_or_default();
    let b_counts = b.counts_or_default();
    let mut counts = a_counts.clone();
    for (k, n) in &b_counts {
        *counts.entry(k.clone()).or_insert(0) += n;
    }

    // Only the reviewer's latest decision counts: "approved" after "requested changes" replaces it.
    let mut decision_at = a.decision_at.clone();
    for (k, t) in &b.decision_at {
        let current = decision_at.get(k).cloned().unwrap_or_default();
        decision_at.insert(k.clone(), later(&current, t));
    }
    if counts.contains_key("approved") && counts.contains_key("changes_requested") {
        let approved_at = decision_at.get("approved").cloned().unwrap_or_default();
        let changes_at = decision_at.get("changes_requested").cloned().unwrap_or_default();
        let older = if approved_at >= changes_at { "changes_requested" } else { "approved" };
        counts.remove(older);
        decision_at.remove(older);
    }

    let kind = PRIORITY
        .iter()
        .find(|k| counts.get(**k).copied().unwrap_or(0) > 0)
        .map(|k| k.to_string())
        .unwrap_or_else(|| a.kind.clone());
    let lead = if b_counts.contains_key(&kind) && b.at >= a.at {
        b
    } else if a_counts.contains_key(&kind) {
        a
    } else {
        b
    };
    let mut ids = a.ids.clone();
    for id in &b.ids {
        if !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    Event {
        kind,
        counts,
        decision_at,
        url: lead.url.clone(),
        at: later(&a.at, &b.at),
        title: if b.title.is_empty() { a.title.clone() } else { b.title.clone() },
        // The newest text wins.
        excerpt: if b.at >= a.at { b.excerpt.clone().or_else(|| a.excerpt.clone()) } else { a.excerpt.clone().or_else(|| b.excerpt.clone()) },
        ids,
        ..a.clone()
    }
}

fn group_key(e: &Event) -> Option<String> {
    e.actor.as_ref().map(|actor| format!("{}|{}", e.pr_id, actor.to_lowercase()))
}

fn sort_newest_first(list: &mut [Event]) {
    list.sort_by(|a, b| b.at.cmp(&a.at));
}

/// Groups events by person and PR, so a review with replies becomes one event. Newest first.
pub fn group_events(events: Vec<Event>) -> Vec<Event> {
    let mut keyed: Vec<(String, Event)> = Vec::new();
    let mut loose = Vec::new();
    for e in events {
        match group_key(&e) {
            None => loose.push(e),
            Some(key) => match keyed.iter_mut().find(|(k, _)| *k == key) {
                Some((_, existing)) => *existing = combine(existing, &e),
                None => keyed.push((key, e)),
            },
        }
    }
    let mut out: Vec<Event> = keyed.into_iter().map(|(_, e)| e).chain(loose).collect();
    sort_newest_first(&mut out);
    out
}

pub const ACTIVITY_WINDOW_MS: i64 = 10 * 60 * 1000;

fn within(a: &Event, b: &Event, window_ms: i64) -> bool {
    (ms(&a.at) - ms(&b.at)).abs() <= window_ms
}

/// Adds new events to the activity list. A new event joins an entry from the same person on the
/// same PR within window_ms, so activity split across two checks still shows as one entry.
pub fn merge_activity(existing: &[Event], incoming: &[Event], window_ms: i64) -> Vec<Event> {
    let mut list = existing.to_vec();
    let mut added = Vec::new();
    for e in incoming {
        let key = group_key(e);
        let found = key.as_ref().and_then(|k| list.iter().position(|x| group_key(x).as_ref() == Some(k) && within(x, e, window_ms)));
        match found {
            Some(i) => {
                added.push(combine(&list[i], e));
                list.remove(i);
            }
            None => added.push(e.clone()),
        }
    }
    let mut out: Vec<Event> = added.into_iter().chain(list).collect();
    sort_newest_first(&mut out);
    out
}

/// Regroups a whole activity list: entries from the same person on the same PR within
/// window_ms of each other become one entry.
pub fn compact_activity(list: &[Event], window_ms: i64) -> Vec<Event> {
    let mut oldest_first = list.to_vec();
    oldest_first.sort_by(|a, b| a.at.cmp(&b.at));
    let mut out: Vec<Event> = Vec::new();
    for e in oldest_first {
        let key = group_key(&e);
        let found = key.as_ref().and_then(|k| out.iter().position(|x| group_key(x).as_ref() == Some(k) && within(x, &e, window_ms)));
        match found {
            Some(i) => out[i] = combine(&out[i], &e),
            None => out.push(e),
        }
    }
    sort_newest_first(&mut out);
    out
}

/// The notification setting for an event kind.
pub fn notify_key(kind: &str) -> &'static str {
    match kind {
        "review_requested" => "reviewRequests",
        "ready_to_merge" => "readyToMerge",
        "comment" => "comments",
        "review_comment" => "reviewComments",
        "approved" => "approved",
        "changes_requested" => "changesRequested",
        "ci_failed" => "ciFailures",
        "conflict" => "conflicts",
        "stale" => "stale",
        _ => "closed",
    }
}

/// Keeps only the kinds the user wants notifications for. None when nothing is left.
pub fn filter_kinds(e: &Event, notify: &Notify) -> Option<Event> {
    let counts: BTreeMap<String, i64> = e
        .counts_or_default()
        .into_iter()
        .filter(|(k, _)| notify.wants(notify_key(k)))
        .collect();
    let kind = PRIORITY.iter().find(|k| counts.contains_key(**k))?;
    Some(Event { kind: kind.to_string(), counts, ..e.clone() })
}

fn join_parts(parts: &[String]) -> String {
    match parts.len() {
        0 => String::new(),
        1 | 2 => parts.join(" and "),
        n => format!("{}, and {}", parts[..n - 1].join(", "), parts[n - 1]),
    }
}

/// What happened, without the person: "approved and left 2 review comments".
pub fn phrase(e: &Event) -> String {
    let c = e.counts_or_default();
    let n = |k: &str| c.get(k).copied().unwrap_or(0);
    let mut parts = Vec::new();
    if n("review_requested") > 0 { parts.push("asked for your review".to_string()); }
    if n("changes_requested") > 0 { parts.push("requested changes".to_string()); }
    if n("approved") > 0 { parts.push("approved".to_string()); }
    if n("ready_to_merge") > 0 { parts.push("ready to merge".to_string()); }
    match n("review_comment") {
        0 => {}
        1 => parts.push("left a review comment".to_string()),
        k => parts.push(format!("left {k} review comments")),
    }
    match n("comment") {
        0 => {}
        1 => parts.push("commented".to_string()),
        k => parts.push(format!("left {k} comments")),
    }
    if n("ci_failed") > 0 { parts.push("checks failed".to_string()); }
    if n("conflict") > 0 { parts.push("merge conflicts".to_string()); }
    if n("stale") > 0 { parts.push("no recent activity".to_string()); }
    if n("merged") > 0 { parts.push("merged".to_string()); }
    if n("closed") > 0 { parts.push("closed".to_string()); }
    let joined = join_parts(&parts);
    if joined.is_empty() { e.kind.clone() } else { joined }
}

/// The comment text a notification quotes, shorter than in Activity.
pub fn quote(e: &Event) -> Option<String> {
    e.excerpt.as_deref().map(|text| crate::github::shorten(text, QUOTE_CHARS)).filter(|q| !q.is_empty())
}

/// Notification title and body, such as "Alice Smith approved: o/r#7" and the PR title.
pub fn describe(e: &Event, people: &BTreeMap<String, String>) -> (String, String) {
    let p = phrase(e);
    let head = match &e.actor {
        Some(actor) => format!("{} {}", people.get(actor).unwrap_or(actor), p),
        None => {
            let mut chars = p.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => p,
            }
        }
    };
    let number = e.number.map(|n| n.to_string()).unwrap_or_default();
    (format!("{}: {}#{}", head, e.repo, number), e.title.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Comment, Review};

    fn pr() -> Pr {
        Pr {
            id: "PR1".into(),
            number: 7,
            title: "Add thing".into(),
            url: "https://github.example.edu/o/r/pull/7".into(),
            repo: "o/r".into(),
            ..Default::default()
        }
    }
    fn comment(id: &str, author: &str) -> Comment {
        Comment { id: id.into(), author: author.into(), created_at: "2026-11-17T12:00:00Z".into(), url: Some("u".into()), body: String::new() }
    }
    fn review(id: &str, state: &str, author: &str, count: i64, at: &str, url: &str) -> Review {
        Review { id: id.into(), state: state.into(), author: author.into(), comment_count: count, submitted_at: Some(at.into()), url: Some(url.into()), commit_oid: None, body: String::new() }
    }
    fn seed(p: &Pr) -> BTreeMap<String, Snapshot> {
        compute_events(None, std::slice::from_ref(p), "me", true).snapshot
    }
    fn event(kind: &str, pr_id: &str, actor: Option<&str>, at: &str, counts: &[(&str, i64)]) -> Event {
        Event {
            kind: kind.into(),
            pr_id: pr_id.into(),
            actor: actor.map(Into::into),
            at: at.into(),
            counts: counts.iter().map(|(k, n)| (k.to_string(), *n)).collect(),
            ..Default::default()
        }
    }
    fn counts(pairs: &[(&str, i64)]) -> BTreeMap<String, i64> {
        pairs.iter().map(|(k, n)| (k.to_string(), *n)).collect()
    }

    #[test]
    fn first_poll_seeds_without_events() {
        let mut p = pr();
        p.comments = vec![comment("c1", "bob")];
        let r = compute_events(None, &[p], "me", true);
        assert!(r.events.is_empty());
        assert_eq!(r.snapshot["PR1"].comments, vec!["c1"]);
    }

    #[test]
    fn new_comment_from_someone_else_is_an_event() {
        let prev = seed(&pr());
        let mut p = pr();
        p.comments = vec![comment("c1", "bob")];
        let r = compute_events(Some(&prev), &[p], "me", true);
        assert_eq!(r.events.len(), 1);
        assert_eq!(r.events[0].kind, "comment");
        assert_eq!(r.events[0].actor.as_deref(), Some("bob"));
        assert_eq!(r.events[0].excerpt, None);
    }

    #[test]
    fn events_quote_the_comment_text() {
        use crate::model::{Thread, ThreadComment};
        let prev = seed(&pr());
        let mut p = pr();
        p.comments = vec![Comment { body: "Looks   good,\nthanks".into(), ..comment("c1", "bob") }];
        let summary = Review { body: "Two small things.".into(), ..review("r1", "CHANGES_REQUESTED", "rh", 0, "2026-11-17T12:00:00Z", "u") };
        // A reply in a review thread has no summary: its text is the thread comment.
        let reply = review("r2", "COMMENTED", "pat", 1, "2026-11-17T12:00:00Z", "u");
        p.reviews = vec![summary, reply];
        p.threads = vec![Thread {
            comments: vec![ThreadComment { author: "pat".into(), body: "Fixed in the next commit?".into(), review_id: Some("r2".into()), ..Default::default() }],
            ..Default::default()
        }];
        let events = compute_events(Some(&prev), &[p], "me", true).events;
        let text: Vec<Option<&str>> = events.iter().map(|e| e.excerpt.as_deref()).collect();
        assert_eq!(text, vec![Some("Looks good, thanks"), Some("Two small things."), Some("Fixed in the next commit?")]);
        let long = Event { excerpt: Some("x".repeat(400)), ..Default::default() };
        assert_eq!(quote(&long).unwrap().chars().count(), QUOTE_CHARS + 1);
    }

    #[test]
    fn grouped_events_keep_the_newest_text() {
        let older = Event { excerpt: Some("first".into()), ..event("review_comment", "P1", Some("rh"), "2026-11-17T22:10:31Z", &[]) };
        let newer = Event { excerpt: None, ..event("approved", "P1", Some("rh"), "2026-11-17T22:10:45Z", &[]) };
        assert_eq!(combine(&older, &newer).excerpt.as_deref(), Some("first"));
        let newest = Event { excerpt: Some("second".into()), ..newer };
        assert_eq!(combine(&older, &newest).excerpt.as_deref(), Some("second"));
        assert_eq!(combine(&newest, &older).excerpt.as_deref(), Some("second"));
    }

    #[test]
    fn own_and_bot_comments_are_skipped() {
        let prev = compute_events(None, &[pr()], "Me", true).snapshot;
        let mut p = pr();
        p.comments = vec![comment("c1", "me"), comment("c2", "github-actions"), comment("c3", "x[bot]")];
        assert_eq!(compute_events(Some(&prev), std::slice::from_ref(&p), "Me", true).events.len(), 0);
        assert_eq!(compute_events(Some(&prev), &[p], "Me", false).events.len(), 2);
    }

    #[test]
    fn review_states_map_to_event_types() {
        let prev = seed(&pr());
        let mut p = pr();
        p.reviews = ["APPROVED", "CHANGES_REQUESTED", "COMMENTED", "DISMISSED", "PENDING"]
            .iter()
            .enumerate()
            .map(|(i, s)| review(&format!("r{i}"), s, &format!("a{i}"), 0, "2026-11-17T12:00:00Z", "u"))
            .collect();
        let kinds: Vec<String> = compute_events(Some(&prev), &[p], "me", true).events.into_iter().map(|e| e.kind).collect();
        assert_eq!(kinds, vec!["approved", "changes_requested", "review_comment"]);
    }

    #[test]
    fn seen_activity_and_new_prs_are_silent() {
        let mut p = pr();
        p.comments = vec![comment("c1", "bob")];
        let prev = seed(&p);
        assert!(compute_events(Some(&prev), std::slice::from_ref(&p), "me", true).events.is_empty());
        let mut other = pr();
        other.id = "PR2".into();
        other.comments = vec![comment("c9", "bob")];
        assert!(compute_events(Some(&prev), &[p, other], "me", true).events.is_empty());
    }

    #[test]
    fn new_review_requests_notify_once() {
        let prev = seed(&pr());
        let mut asked = pr();
        asked.id = "PR2".into();
        asked.relation = "review-requested".into();
        asked.author = "amy".into();
        asked.requested_by = BTreeMap::from([("Me".to_string(), "bc".to_string())]);
        asked.requested_at = BTreeMap::from([("Me".to_string(), "2026-11-17T12:00:00Z".to_string())]);
        let r = compute_events(Some(&prev), &[pr(), asked.clone()], "me", true);
        assert_eq!(r.events.len(), 1);
        assert_eq!((r.events[0].kind.as_str(), r.events[0].actor.as_deref(), r.events[0].at.as_str()), ("review_requested", Some("bc"), "2026-11-17T12:00:00Z"));
        assert_eq!(describe(&r.events[0], &BTreeMap::new()).0, "bc asked for your review: o/r#7");
        // Already notified: nothing on the next check. The first check after a start is silent too.
        assert!(compute_events(Some(&r.snapshot), std::slice::from_ref(&asked), "me", true).events.is_empty());
        assert!(compute_events(None, std::slice::from_ref(&asked), "me", true).events.is_empty());
        // Without who asked, the author asked. Asked again after you reviewed: notified again.
        let mut reviewed = asked.clone();
        reviewed.relation = "reviewed".into();
        reviewed.requested_by.clear();
        let after_review = compute_events(None, std::slice::from_ref(&reviewed), "me", true).snapshot;
        let again = Pr { relation: "review-requested".into(), ..reviewed };
        let r = compute_events(Some(&after_review), &[again], "me", true);
        assert_eq!((r.events.len(), r.events[0].actor.as_deref()), (1, Some("amy")));
    }

    #[test]
    fn ready_to_merge_notifies_when_it_turns_ready() {
        let prev = seed(&pr());
        let ready = Pr { ready_to_merge: true, ..pr() };
        let r = compute_events(Some(&prev), std::slice::from_ref(&ready), "me", true);
        assert_eq!(r.events.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>(), vec!["ready_to_merge"]);
        assert_eq!(describe(&r.events[0], &BTreeMap::new()).0, "Ready to merge: o/r#7");
        assert!(compute_events(Some(&r.snapshot), std::slice::from_ref(&ready), "me", true).events.is_empty());
        // Snapshots from before the ready flag existed don't notify about PRs that were ready already.
        let mut old = prev.clone();
        old.get_mut("PR1").unwrap().ready = None;
        assert!(compute_events(Some(&old), &[ready], "me", true).events.is_empty());
    }

    #[test]
    fn gone_prs_then_merged_or_closed() {
        let mut p2 = pr();
        p2.id = "PR2".into();
        p2.number = 8;
        let prev = compute_events(None, &[pr(), p2], "me", true).snapshot;
        let r = compute_events(Some(&prev), &[pr()], "me", true);
        assert_eq!(r.gone_ids, vec!["PR2"]);
        let states = vec![
            serde_json::json!({ "id": "PR2", "state": "MERGED", "merged": true, "number": 8 }),
            serde_json::json!({ "id": "PR3", "state": "OPEN" }),
        ];
        let ev = closed_events(&states, Some(&prev));
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].kind, "merged");
        assert_eq!(ev[0].repo, "o/r");
    }

    #[test]
    fn bot_detection() {
        assert!(is_bot("dependabot[bot]"));
        assert!(is_bot("github-actions"));
        assert!(!is_bot("octocat"));
    }

    fn reply_then_approve() -> Vec<Event> {
        let prev = seed(&pr());
        let mut p = pr();
        p.reviews = vec![
            review("r1", "COMMENTED", "rh", 1, "2026-11-17T22:10:29Z", "u1"),
            review("r2", "COMMENTED", "rh", 1, "2026-11-17T22:10:31Z", "u2"),
            review("r3", "APPROVED", "rh", 0, "2026-11-17T22:10:45Z", "u3"),
        ];
        compute_events(Some(&prev), &[p], "me", true).events
    }

    #[test]
    fn replies_and_an_approval_group_into_one_event() {
        let grouped = group_events(reply_then_approve());
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].kind, "approved");
        assert_eq!(grouped[0].counts, counts(&[("review_comment", 2), ("approved", 1)]));
        assert_eq!(grouped[0].url.as_deref(), Some("u3"));
        assert_eq!(describe(&grouped[0], &BTreeMap::new()).0, "rh approved and left 2 review comments: o/r#7");
    }

    #[test]
    fn a_later_approval_replaces_an_earlier_change_request() {
        let prev = seed(&pr());
        let mut p = pr();
        p.reviews = vec![
            review("r1", "CHANGES_REQUESTED", "rh", 0, "2026-11-17T19:43:30Z", "u1"),
            review("r2", "COMMENTED", "rh", 1, "2026-11-17T22:10:29Z", "u2"),
            review("r3", "APPROVED", "rh", 0, "2026-11-17T22:10:45Z", "u3"),
        ];
        let e = group_events(compute_events(Some(&prev), &[p], "me", true).events).remove(0);
        assert_eq!(e.counts, counts(&[("review_comment", 1), ("approved", 1)]));
        assert_eq!(e.kind, "approved");

        let mut flipped = pr();
        flipped.reviews = vec![
            review("r1", "APPROVED", "rh", 0, "2026-11-17T19:00:00Z", "u"),
            review("r2", "CHANGES_REQUESTED", "rh", 0, "2026-11-17T20:00:00Z", "u"),
        ];
        let f = group_events(compute_events(Some(&prev), &[flipped], "me", true).events).remove(0);
        assert_eq!(f.counts, counts(&[("changes_requested", 1)]));
    }

    #[test]
    fn different_people_or_prs_stay_separate() {
        let a = event("comment", "P1", Some("a"), "2026-01-01T00:00:00Z", &[("comment", 1)]);
        let b = Event { actor: Some("b".into()), ..a.clone() };
        let c = Event { pr_id: "P2".into(), ..a.clone() };
        assert_eq!(group_events(vec![a, b, c]).len(), 3);
    }

    #[test]
    fn activity_split_across_checks_merges_within_the_window() {
        let first = event("review_comment", "P1", Some("rh"), "2026-11-17T22:10:31Z", &[("review_comment", 2)]);
        let second = event("approved", "P1", Some("rh"), "2026-11-17T22:10:45Z", &[("approved", 1)]);
        let merged = merge_activity(std::slice::from_ref(&first), std::slice::from_ref(&second), ACTIVITY_WINDOW_MS);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].counts, counts(&[("review_comment", 2), ("approved", 1)]));
        let much_later = Event { at: "2026-11-17T23:30:00Z".into(), ..second };
        assert_eq!(merge_activity(&[first], &[much_later], ACTIVITY_WINDOW_MS).len(), 2);
    }

    #[test]
    fn an_old_activity_list_is_regrouped() {
        let old = vec![
            Event { url: Some("a140".into()), ..event("approved", "P140", Some("rh43278"), "2026-11-17T22:10:45Z", &[]) },
            event("review_comment", "P140", Some("rh43278"), "2026-11-17T22:10:31Z", &[]),
            event("review_comment", "P140", Some("rh43278"), "2026-11-17T22:10:29Z", &[]),
            event("approved", "P285", Some("rh43278"), "2026-11-17T22:08:45Z", &[]),
            event("review_comment", "P285", Some("rh43278"), "2026-11-17T22:08:34Z", &[]),
            event("review_comment", "P285", Some("rh43278"), "2026-11-17T22:08:33Z", &[]),
            event("review_comment", "P285", Some("rh43278"), "2026-11-17T22:08:32Z", &[]),
            event("merged", "P9", None, "2026-11-17T21:00:00Z", &[]),
        ];
        let out = compact_activity(&old, ACTIVITY_WINDOW_MS);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].counts, counts(&[("review_comment", 2), ("approved", 1)]));
        assert_eq!(out[0].url.as_deref(), Some("a140"));
        assert_eq!(out[1].counts, counts(&[("review_comment", 3), ("approved", 1)]));
    }

    #[test]
    fn the_same_reviews_arriving_twice_are_not_counted_twice() {
        let merged = merge_activity(&group_events(reply_then_approve()), &group_events(reply_then_approve()), ACTIVITY_WINDOW_MS);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].counts, counts(&[("review_comment", 2), ("approved", 1)]));
    }

    #[test]
    fn notification_settings_remove_kinds() {
        let e = group_events(reply_then_approve()).remove(0);
        let only_approvals = Notify { review_comments: false, ..Notify::default() };
        assert_eq!(filter_kinds(&e, &only_approvals).unwrap().counts, counts(&[("approved", 1)]));
        let none = Notify { review_comments: false, approved: false, ..Notify::default() };
        assert!(filter_kinds(&e, &none).is_none());
    }

    #[test]
    fn checks_failing_on_a_new_commit_alert_once() {
        let mut base = pr();
        base.head_oid = Some("a1".into());
        base.ci_state = Some("PENDING".into());
        base.mergeable = "MERGEABLE".into();
        let prev = seed(&base);
        let failed = Pr { ci_state: Some("FAILURE".into()), ..base.clone() };
        let first = compute_events(Some(&prev), std::slice::from_ref(&failed), "me", true);
        assert_eq!(first.events.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>(), vec!["ci_failed"]);
        assert_eq!(first.events[0].url.as_deref(), Some(format!("{}/checks", base.url).as_str()));
        assert!(compute_events(Some(&first.snapshot), std::slice::from_ref(&failed), "me", true).events.is_empty());
        let new_commit = Pr { head_oid: Some("b2".into()), ..failed };
        assert_eq!(compute_events(Some(&first.snapshot), &[new_commit], "me", true).events.len(), 1);
    }

    #[test]
    fn merge_conflicts_alert_once_and_ignore_unknown() {
        let base = Pr { mergeable: "MERGEABLE".into(), ci_state: Some("SUCCESS".into()), ..pr() };
        let s0 = seed(&base);
        let r1 = compute_events(Some(&s0), &[Pr { mergeable: "CONFLICTING".into(), ..base.clone() }], "me", true);
        assert_eq!(r1.events[0].kind, "conflict");
        let r2 = compute_events(Some(&r1.snapshot), &[Pr { mergeable: "UNKNOWN".into(), ..base.clone() }], "me", true);
        let r3 = compute_events(Some(&r2.snapshot), &[Pr { mergeable: "CONFLICTING".into(), ..base }], "me", true);
        assert_eq!(r2.events.len() + r3.events.len(), 0);
        assert_eq!(describe(&r1.events[0], &BTreeMap::new()).0, "Merge conflicts: o/r#7");
    }

    #[test]
    fn going_stale_alerts_once() {
        let s0 = seed(&pr());
        let stale = Pr { stale: true, ..pr() };
        let r1 = compute_events(Some(&s0), std::slice::from_ref(&stale), "me", true);
        assert_eq!(r1.events[0].kind, "stale");
        assert!(compute_events(Some(&r1.snapshot), &[stale], "me", true).events.is_empty());
        assert_eq!(describe(&r1.events[0], &BTreeMap::new()).0, "No recent activity: o/r#7");
    }
}
