//! The engine: polls GitHub, turns changes into notifications, and keeps the state the window
//! shows. It runs in the main process, so it keeps working while the window is closed.

use crate::diff::{self, ACTIVITY_WINDOW_MS};
use crate::github::{self, GhError};
use crate::model::{Event, Pr};
use crate::notify::Notifier;
use crate::settings::{self, Settings};
use crate::store::{self, PersistState, Snooze};
use crate::time::{iso_from_ms, ms, now_iso, now_ms};
use crate::{merged, quiet, status, tray, usage, window};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const MAX_ACTIVITY: usize = 200;
const MAX_BACKOFF_MS: i64 = 10 * 60 * 1000;
const LOW_RATE_LIMIT: i64 = 100;
const GROUP_NOTIFICATIONS_OVER: usize = 3;
/// Wait this long after the newest event before notifying, so a burst arrives as one.
const SETTLE_MS: i64 = 20 * 1000;
/// Never hold an event longer than this, even with clock skew.
const MAX_HOLD_MS: i64 = 90 * 1000;
const MAX_QUIET_QUEUE: usize = 200;
/// How often to search for your merged PRs, to catch merges while the app was closed.
const MERGED_SEARCH_MS: i64 = 15 * 60 * 1000;

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Data {
    pub prs: Vec<Pr>,
    pub viewer: Option<String>,
    pub viewer_name: Option<String>,
    pub rate_limit: Option<Value>,
    pub last_updated: Option<String>,
    pub error: Option<String>,
}

pub struct Inner {
    pub settings: Settings,
    pub has_token: bool,
    pub state: PersistState,
    pub data: Data,
    pub polling: bool,
    pub failures: u32,
    pub next_poll_at: Option<i64>,
    pub changing: bool,
    /// When the last merged-PR search ran. 0 makes the next check run it.
    pub last_merged_search: i64,
    seq: u64,
}

pub struct Engine {
    pub app: AppHandle,
    pub dir: PathBuf,
    inner: Mutex<Inner>,
    wake: tokio::sync::Notify,
    /// A PR to select once a window opened from a notification finishes loading.
    pending_focus: Mutex<Option<String>>,
    pub notifier: Notifier,
    /// Test runs set MW_NO_NOTIFY=1, so they never notify.
    silent: bool,
}

/// Regroups the activity list, refreshes each entry's text, and caps its length.
pub fn tidy_activity(list: &[Event]) -> Vec<Event> {
    diff::compact_activity(list, ACTIVITY_WINDOW_MS)
        .into_iter()
        .map(|mut e| {
            e.summary = Some(diff::phrase(&e));
            e
        })
        .take(MAX_ACTIVITY)
        .collect()
}

fn snoozed_now(snoozed: &BTreeMap<String, Snooze>, pr_id: &str, now: i64) -> bool {
    snoozed.get(pr_id).is_some_and(|s| s.until.as_deref().is_none_or(|u| ms(u) > now))
}

/// Drops expired snoozes and PRs that are no longer open.
fn prune_snoozes(snoozed: &BTreeMap<String, Snooze>, open: &HashSet<String>, now: i64) -> BTreeMap<String, Snooze> {
    snoozed
        .iter()
        .filter(|(id, s)| open.contains(*id) && s.until.as_deref().is_none_or(|u| ms(u) > now))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// The PR all these events are about, or None when they cover more than one.
fn only_pr(events: &[Event]) -> Option<String> {
    let ids: HashSet<&str> = events.iter().map(|e| e.pr_id.as_str()).collect();
    (ids.len() == 1).then(|| events[0].pr_id.clone())
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

impl Engine {
    pub fn new(app: AppHandle, dir: PathBuf) -> Arc<Self> {
        let settings: Settings = store::read_json(&dir, "settings.json");
        let mut state: PersistState = store::read_json(&dir, "state.json");
        state.activity = tidy_activity(&state.activity);
        Arc::new(Engine {
            app,
            dir,
            inner: Mutex::new(Inner {
                settings,
                has_token: settings::read_token().is_some(),
                state,
                data: Data::default(),
                polling: false,
                failures: 0,
                next_poll_at: None,
                changing: false,
                last_merged_search: 0,
                seq: 0,
            }),
            wake: tokio::sync::Notify::new(),
            pending_focus: Mutex::new(None),
            notifier: Notifier::default(),
            silent: std::env::var("MW_NO_NOTIFY").is_ok_and(|v| v == "1"),
        })
    }

    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save_state(&self, inner: &Inner) {
        store::write_json(&self.dir, "state.json", &inner.state);
    }

    pub fn save_settings_file(&self, s: &Settings) {
        store::write_json(&self.dir, "settings.json", s);
    }

    // ---------- Window messages ----------

    pub fn snapshot_for_window(&self) -> Value {
        let mut i = self.lock();
        i.seq += 1;
        json!({
            "seq": i.seq,
            "settings": settings::public_view(&i.settings, i.has_token),
            "data": i.data,
            "activity": i.state.activity,
            "unread": i.state.unread,
            "people": i.state.people,
            "snoozed": i.state.snoozed,
            "merged": merged::prune(i.state.merged.clone(), i.settings.merged_days, now_ms()),
            "usage": usage::summary(),
            "polling": i.polling,
            "nextPollAt": i.next_poll_at,
        })
    }

    /// Sends the latest state to the window, when one is open.
    pub fn broadcast(&self) {
        if self.app.get_webview_window(window::MAIN).is_some() {
            let _ = self.app.emit_to(window::MAIN, "state", self.snapshot_for_window());
        }
    }

    /// Called when a window finishes loading: sends the state, then any PR to select.
    pub fn on_window_ready(&self) {
        self.broadcast();
        self.update_tray();
        let focus = self.pending_focus.lock().ok().and_then(|mut f| f.take());
        if let Some(id) = focus {
            let _ = self.app.emit_to(window::MAIN, "pr:focus", id);
        }
    }

    pub fn update_tray(&self) {
        let count = {
            let i = self.lock();
            let now = now_ms();
            i.state.unread.keys().filter(|id| !snoozed_now(&i.state.snoozed, id, now)).count()
        };
        tray::update(&self.app, count);
    }

    // ---------- Polling ----------

    pub async fn token(&self, s: &Settings) -> Result<String, GhError> {
        if s.token_source == "gh" {
            github::token_from_gh_cli(&s.host).await
        } else {
            settings::read_token().ok_or_else(|| GhError { message: "No personal access token is saved. Open Settings to add one.".into(), retry_at: None })
        }
    }

    pub fn poll_now(&self) {
        self.lock().failures = 0;
        self.wake.notify_one();
    }

    /// Checks GitHub, then waits for the interval or a request to check now. Runs until exit.
    pub async fn run(self: Arc<Self>) {
        loop {
            let delay = self.poll_once().await.max(1000);
            self.lock().next_poll_at = Some(now_ms() + delay);
            self.broadcast();
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(delay as u64)) => {}
                _ = self.wake.notified() => {}
            }
        }
    }

    async fn poll_once(&self) -> i64 {
        let s = {
            let mut i = self.lock();
            i.polling = true;
            i.settings.clone()
        };
        self.broadcast();
        let host = github::normalize_host(&s.host);
        let base = s.interval_seconds * 1000;
        let (released, delay) = match self.check(&s, &host, base).await {
            Ok(r) => r,
            Err(e) => {
                let mut i = self.lock();
                i.failures += 1;
                i.data.error = Some(e.message.clone());
                let mut delay = (base * 2_i64.pow(i.failures.min(6))).min(MAX_BACKOFF_MS);
                if let Some(at) = e.retry_at {
                    delay = delay.max(at - now_ms() + 5000);
                }
                (Vec::new(), delay)
            }
        };
        self.lock().polling = false;
        self.notify(released);
        self.flush_quiet_queue();
        self.update_tray();
        delay
    }

    /// One check. Returns the events to notify about now and the delay before the next check.
    async fn check(&self, s: &Settings, host: &str, mut delay: i64) -> Result<(Vec<Event>, i64), GhError> {
        let token = self.token(s).await?;
        let res = github::fetch_pull_requests(host, &token, s.include_review_requests, "check").await?;
        let now = now_ms();
        let prs = status::annotate(res.prs, &res.viewer, s.ignore_bots, s.stale_days, now);

        // A different host or account starts fresh, without old events.
        let (same, prev) = {
            let i = self.lock();
            let same = i.state.host.as_deref() == Some(host) && i.state.viewer.as_deref() == Some(res.viewer.as_str());
            (same, if same { i.state.snapshot.clone() } else { None })
        };
        let computed = diff::compute_events(prev.as_ref(), &prs, &res.viewer, s.ignore_bots);
        let mut fresh = computed.events;
        let mut found_merged = Vec::new();
        let mut merged_people = BTreeMap::new();
        if !computed.gone_ids.is_empty() {
            match github::fetch_pr_states(host, &token, &computed.gone_ids).await {
                Ok(states) => {
                    fresh.extend(diff::closed_events(&states, prev.as_ref()));
                    found_merged.extend(states.iter().filter_map(github::merged_from));
                }
                Err(e) => eprintln!("Could not check closed PRs: {e}"),
            }
        }
        // Every 15 minutes, and after the window changes, search for your merged PRs too.
        let search_due = now - self.lock().last_merged_search >= MERGED_SEARCH_MS;
        if search_due {
            match github::fetch_merged(host, &token, &merged::search_since(s.merged_days, now)).await {
                Ok((list, people)) => {
                    found_merged.extend(list);
                    merged_people = people;
                    self.lock().last_merged_search = now;
                }
                Err(e) => eprintln!("Could not search merged PRs: {e}"),
            }
        }

        let mut i = self.lock();
        // Group by person and PR, including events held back from the last check. A reviewer
        // often posts thread replies and then approves within seconds, so very recent activity
        // waits briefly and arrives as one notification.
        let held = if same { i.state.pending.clone() } else { Vec::new() };
        let mut ready = Vec::new();
        let mut pending = Vec::new();
        for mut e in diff::group_events(held.into_iter().chain(fresh).collect()) {
            let since = *e.held_since.get_or_insert(now);
            if e.actor.is_some() && now - ms(&e.at) < SETTLE_MS && now - since < MAX_HOLD_MS {
                pending.push(e);
            } else {
                e.held_since = None;
                ready.push(e);
            }
        }

        let open: HashSet<String> = prs.iter().map(|p| p.id.clone()).collect();
        let mut unread = if same { i.state.unread.clone() } else { BTreeMap::new() };
        unread.retain(|id, _| open.contains(id));
        for e in &ready {
            if open.contains(&e.pr_id) {
                *unread.entry(e.pr_id.clone()).or_insert(0) += 1;
            }
        }
        let empty: Vec<Event> = Vec::new();
        let activity = tidy_activity(&diff::merge_activity(if same { &i.state.activity } else { &empty }, &ready, ACTIVITY_WINDOW_MS));
        // Profile names seen so far, so people show by name even after they leave the list.
        let mut people = if same { i.state.people.clone() } else { BTreeMap::new() };
        people.extend(res.people);
        people.extend(merged_people);
        let merged_list = merged::combine(if same { &i.state.merged } else { &[] }, found_merged, s.merged_days, now);
        let snoozed = if same { prune_snoozes(&i.state.snoozed, &open, now) } else { BTreeMap::new() };
        let quiet_queue = if same { i.state.quiet_queue.clone() } else { Vec::new() };
        if !pending.is_empty() {
            delay = delay.min(SETTLE_MS);
        }
        i.state = PersistState {
            host: Some(host.to_string()),
            viewer: Some(res.viewer.clone()),
            snapshot: Some(computed.snapshot),
            unread,
            pending,
            activity,
            people,
            snoozed,
            quiet_queue,
            merged: merged_list,
        };
        self.save_state(&i);

        if let Some(rl) = &res.rate_limit {
            if rl["remaining"].as_i64().is_some_and(|r| r < LOW_RATE_LIMIT) {
                if let Some(reset) = rl["resetAt"].as_str() {
                    delay = delay.max(ms(reset) - now + 5000);
                }
            }
        }
        i.data = Data {
            prs,
            viewer: Some(res.viewer),
            viewer_name: Some(res.viewer_name),
            rate_limit: res.rate_limit,
            last_updated: Some(now_iso()),
            error: None,
        };
        i.failures = 0;
        Ok((ready, delay))
    }

    // ---------- Notifications ----------

    fn notify(&self, events: Vec<Event>) {
        if self.silent || events.is_empty() {
            return;
        }
        let (wanted, in_quiet, people) = {
            let i = self.lock();
            let now = now_ms();
            let wanted: Vec<Event> = events
                .iter()
                .filter(|e| !snoozed_now(&i.state.snoozed, &e.pr_id, now))
                .filter_map(|e| diff::filter_kinds(e, &i.settings.notify))
                .collect();
            (wanted, quiet::quiet_now(&i.settings.quiet_hours), i.state.people.clone())
        };
        if wanted.is_empty() {
            return;
        }
        // In quiet hours, hold notifications for one summary when quiet hours end.
        if in_quiet {
            let mut i = self.lock();
            i.state.quiet_queue.extend(wanted);
            let extra = i.state.quiet_queue.len().saturating_sub(MAX_QUIET_QUEUE);
            i.state.quiet_queue.drain(..extra);
            self.save_state(&i);
            return;
        }
        if wanted.len() > GROUP_NOTIFICATIONS_OVER {
            let prs: HashSet<&str> = wanted.iter().map(|e| e.pr_id.as_str()).collect();
            let body: Vec<String> = wanted.iter().take(3).map(|e| diff::describe(e, &people).0).collect();
            self.notifier.show(&self.app, &format!("{} updates on {} PR(s)", wanted.len(), prs.len()), &body.join("\n"), only_pr(&wanted));
            return;
        }
        for e in &wanted {
            let (title, body) = diff::describe(e, &people);
            self.notifier.show(&self.app, &title, &body, Some(e.pr_id.clone()));
        }
    }

    /// After quiet hours end, sends one summary of the held notifications.
    fn flush_quiet_queue(&self) {
        if self.silent {
            return;
        }
        let (queue, people) = {
            let mut i = self.lock();
            if i.state.quiet_queue.is_empty() || quiet::quiet_now(&i.settings.quiet_hours) {
                return;
            }
            let queue = std::mem::take(&mut i.state.quiet_queue);
            self.save_state(&i);
            (queue, i.state.people.clone())
        };
        let prs: HashSet<&str> = queue.iter().map(|e| e.pr_id.as_str()).collect();
        let title = format!("While you were away: {} on {}", plural(queue.len(), "update"), plural(prs.len(), "PR"));
        let body: Vec<String> = queue.iter().rev().take(3).map(|e| diff::describe(e, &people).0).collect();
        self.notifier.show(&self.app, &title, &body.join("\n"), only_pr(&queue));
    }

    /// MW_TEST_NOTIFICATION=1 sends one notification about the first PR, to test how the
    /// system names it and what a click does.
    pub fn send_test_notification(&self) {
        let pr = self.lock().data.prs.first().cloned();
        if let Some(pr) = pr {
            self.notifier.show(&self.app, "Test notification from Mergewatch", &format!("Select this to open {} #{} in Mergewatch.", pr.repo, pr.number), Some(pr.id));
        }
    }

    /// Opens the window and selects the PR a notification was about.
    pub fn open_from_notification(&self, pr_id: Option<String>) {
        if let Some(id) = &pr_id {
            if self.app.get_webview_window(window::MAIN).is_some() {
                let _ = self.app.emit_to(window::MAIN, "pr:focus", id.clone());
            } else if let Ok(mut f) = self.pending_focus.lock() {
                *f = Some(id.clone());
            }
        }
        window::show_window(&self.app);
        if let Some(id) = pr_id {
            self.mark_read(&id);
        }
    }

    // ---------- Changes from the window ----------

    pub fn mark_read(&self, pr_id: &str) {
        // A PR you've seen needs no notifications waiting in the notification center.
        self.notifier.dismiss(pr_id);
        let changed = {
            let mut i = self.lock();
            let changed = i.state.unread.remove(pr_id).is_some();
            if changed {
                self.save_state(&i);
            }
            changed
        };
        if changed {
            self.update_tray();
            self.broadcast();
        }
    }

    pub fn set_snooze(&self, pr_id: &str, mode: &str) {
        {
            let mut i = self.lock();
            let now = now_ms();
            match mode {
                "mute" => {
                    i.state.snoozed.insert(pr_id.to_string(), Snooze { until: None });
                }
                "1h" | "1d" => {
                    let span = if mode == "1h" { 3_600_000 } else { 86_400_000 };
                    i.state.snoozed.insert(pr_id.to_string(), Snooze { until: Some(iso_from_ms(now + span)) });
                }
                _ => {
                    i.state.snoozed.remove(pr_id);
                }
            }
            self.save_state(&i);
        }
        self.update_tray();
        self.broadcast();
    }

    pub fn clear_activity(&self) {
        self.notifier.clear_all();
        {
            let mut i = self.lock();
            i.state.activity.clear();
            i.state.unread.clear();
            self.save_state(&i);
        }
        self.update_tray();
        self.broadcast();
    }

    /// Runs one change on a PR in the current list on GitHub, then checks again.
    pub async fn change_pr(&self, pr_id: &str, action: PrChange) -> Value {
        let (pr, s) = {
            let mut i = self.lock();
            let Some(pr) = i.data.prs.iter().find(|p| p.id == pr_id).cloned() else {
                return json!({ "ok": false, "error": "That pull request is no longer in the list." });
            };
            if pr.relation != "author" || !pr.viewer_can_update {
                return json!({ "ok": false, "error": "You can change only your own pull requests." });
            }
            if i.changing {
                return json!({ "ok": false, "error": "Another change is still in progress." });
            }
            i.changing = true;
            (pr, i.settings.clone())
        };
        let host = github::normalize_host(&s.host);
        let result = async {
            let token = self.token(&s).await?;
            match action {
                PrChange::ReRequest => {
                    if pr.re_review.is_empty() {
                        return Err(GhError { message: "Nobody needs to be asked again.".into(), retry_at: None });
                    }
                    let ids: Vec<String> = pr.re_review.iter().map(|r| r.id.clone()).collect();
                    github::request_reviews(&host, &token, &pr.id, &ids).await?;
                    Ok(json!({ "logins": pr.re_review.iter().map(|r| r.login.clone()).collect::<Vec<_>>() }))
                }
                PrChange::Draft(draft) => {
                    github::set_draft(&host, &token, &pr.id, draft).await?;
                    Ok(json!({ "draft": draft }))
                }
            }
        }
        .await;
        self.lock().changing = false;
        self.poll_now();
        match result {
            Ok(mut v) => {
                v["ok"] = json!(true);
                v
            }
            Err(e) => {
                let lower = e.message.to_lowercase();
                let scope = if ["not accessible", "permission", "scope"].iter().any(|w| lower.contains(w)) {
                    " The token needs write access to pull requests."
                } else {
                    ""
                };
                json!({ "ok": false, "error": format!("{}{}", e.message, scope) })
            }
        }
    }
}

pub enum PrChange {
    ReRequest,
    Draft(bool),
}
