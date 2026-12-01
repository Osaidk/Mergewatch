//! The engine: polls GitHub, turns changes into notifications, and keeps the state the window
//! shows. It runs in the main process, so it keeps working while the window is closed.

use crate::diff::{self, ACTIVITY_WINDOW_MS};
use crate::github::{self, BehindQuery, GhError};
use crate::model::{BranchRules, Event, MergedPr, Pr};
use crate::notify::Notifier;
use crate::popup::{self, Card, Popups};
use crate::settings::{self, Settings};
use crate::store::{self, PersistState, Snooze};
use crate::time::{iso_from_ms, ms, now_iso, now_ms};
use crate::{flaky, merged, quiet, status, tray, usage, window};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use futures_util::stream::{self, StreamExt};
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
/// Branch rules change rarely, so they're fetched once an hour per repository and branch.
const RULES_TTL_MS: i64 = 60 * 60 * 1000;
/// The base branch moves without the PR changing, so "behind" is checked every 10 minutes.
const BEHIND_TTL_MS: i64 = 10 * 60 * 1000;
const MAX_JOB_CACHE: usize = 100;
/// How often a check asks for every field of every PR. Between full checks, a light check asks
/// only whether each PR changed, and fetches the full fields of the ones that did.
const FULL_CHECK_MS: i64 = 10 * 60 * 1000;
/// How long a token is reused before it's read again from GitHub CLI or the credential store.
/// Reading it from GitHub CLI starts a process, which can show the busy pointer on Windows.
const TOKEN_TTL_MS: i64 = 30 * 60 * 1000;
/// While the window is closed and you haven't used the computer for this long, you're away.
const AWAY_AFTER_MS: i64 = 10 * 60 * 1000;
/// How often to check while you're away, unless the interval is longer already.
const AWAY_INTERVAL_MS: i64 = 5 * 60 * 1000;
/// How often to look at whether you've gone away or come back, while waiting for a check.
const AWAY_LOOK_MS: i64 = 15 * 1000;
/// Requests sent at once by checks that need one request per repository or commit.
const PARALLEL: usize = 6;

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
    /// When the release tracker last ran. 0 makes the next check run it.
    pub last_release_check: i64,
    /// When the last full check ran. 0 makes the next check a full one.
    pub last_full_check: i64,
    /// The server doesn't know a field the light check asks for, so every check is a full one.
    light_unsupported: bool,
    /// PR ID to (fingerprint, the PR's full search node), from the last check.
    pr_nodes: HashMap<String, (String, Value)>,
    /// PR ID to (head commit, when checked, commits behind the base branch).
    behind: HashMap<String, (String, i64, i64)>,
    /// "owner/repo|branch" to (when fetched, rules).
    rules: HashMap<String, (i64, BranchRules)>,
    /// "owner/repo|commit|target" to whether target contains commit. Commits never change.
    contains: HashMap<String, bool>,
    /// PR ID to (updatedAt when fetched, unresolved review threads).
    threads: HashMap<String, (String, Vec<crate::model::Thread>)>,
    /// Failed job details by job ID. A finished job's log never changes.
    jobs: HashMap<i64, Value>,
    seq: u64,
}

pub struct Engine {
    pub app: AppHandle,
    pub dir: PathBuf,
    inner: Mutex<Inner>,
    wake: tokio::sync::Notify,
    /// A PR to select once a window opened from a notification finishes loading.
    pending_focus: Mutex<Option<String>>,
    /// Open the quick switcher once a window opened by the shortcut finishes loading.
    pending_switcher: Mutex<bool>,
    pub notifier: Notifier,
    pub popups: Popups,
    /// Test runs set MW_NO_NOTIFY=1, so they never notify.
    silent: bool,
    /// The last token read: (token source and host, token, when read).
    token_cache: Mutex<Option<(String, String, i64)>>,
}

/// The merge method to use on a PR: the one asked for, or the one you used last in the
/// repository, or the first one it allows. None when the asked method isn't allowed.
pub fn pick_merge_method(pr: &Pr, wanted: Option<&str>) -> Option<String> {
    let allowed = |m: &str| pr.merge_methods.iter().any(|x| x == m);
    match wanted {
        Some(m) => allowed(m).then(|| m.to_string()),
        None => pr.default_merge_method.clone().filter(|m| allowed(m)).or_else(|| pr.merge_methods.first().cloned()),
    }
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
                last_release_check: 0,
                last_full_check: 0,
                light_unsupported: false,
                pr_nodes: HashMap::new(),
                behind: HashMap::new(),
                rules: HashMap::new(),
                contains: HashMap::new(),
                threads: HashMap::new(),
                jobs: HashMap::new(),
                seq: 0,
            }),
            wake: tokio::sync::Notify::new(),
            pending_focus: Mutex::new(None),
            pending_switcher: Mutex::new(false),
            notifier: Notifier::default(),
            popups: Popups::default(),
            silent: std::env::var("MW_NO_NOTIFY").is_ok_and(|v| v == "1"),
            token_cache: Mutex::new(None),
        })
    }

    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save_state(&self, inner: &Inner) {
        store::write_json_later(&self.dir, "state.json", &inner.state);
    }

    pub fn save_settings_file(&self, s: &Settings) {
        store::write_json_later(&self.dir, "settings.json", s);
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

    /// Tells the window a check started or stopped, without sending the whole state.
    fn broadcast_polling(&self) {
        if self.app.get_webview_window(window::MAIN).is_some() {
            let (polling, next) = {
                let i = self.lock();
                (i.polling, i.next_poll_at)
            };
            let _ = self.app.emit_to(window::MAIN, "polling", json!({ "polling": polling, "nextPollAt": next }));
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
        let switcher = self.pending_switcher.lock().map(|mut f| std::mem::take(&mut *f)).unwrap_or(false);
        if switcher {
            let _ = self.app.emit_to(window::MAIN, "switcher:open", true);
        }
    }

    /// Opens the quick switcher. When the window was hidden or in the tray, the switcher
    /// remembers that, so it can hide the window again when you're done.
    pub fn open_switcher(&self) {
        match self.app.get_webview_window(window::MAIN) {
            Some(w) => {
                let in_front = w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) && w.is_focused().unwrap_or(false);
                window::show_window(&self.app);
                let _ = self.app.emit_to(window::MAIN, "switcher:open", !in_front);
            }
            None => {
                if let Ok(mut f) = self.pending_switcher.lock() {
                    *f = true;
                }
                window::show_window(&self.app);
            }
        }
    }

    /// The tray badge counts unread PRs that aren't snoozed or in a muted repository.
    pub fn update_tray(&self) {
        let count = {
            let i = self.lock();
            let now = now_ms();
            let muted = |id: &str| i.data.prs.iter().any(|p| p.id == id && i.settings.muted_repos.contains(&p.repo));
            i.state.unread.keys().filter(|id| !snoozed_now(&i.state.snoozed, id, now) && !muted(id)).count()
        };
        tray::update(&self.app, count);
    }

    // ---------- Polling ----------

    /// The token for these settings. It's reused for 30 minutes, or until GitHub rejects it.
    pub async fn token(&self, s: &Settings) -> Result<String, GhError> {
        let key = format!("{}|{}", s.token_source, github::normalize_host(&s.host));
        let rejected = github::TOKEN_REJECTED.swap(false, std::sync::atomic::Ordering::Relaxed);
        if !rejected {
            let cache = self.token_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((k, token, at)) = cache.as_ref() {
                if *k == key && now_ms() - at < TOKEN_TTL_MS {
                    return Ok(token.clone());
                }
            }
        }
        self.fresh_token(s).await
    }

    /// Reads the token again and keeps it for the next requests.
    pub async fn fresh_token(&self, s: &Settings) -> Result<String, GhError> {
        let token = self.read_token(s).await?;
        let key = format!("{}|{}", s.token_source, github::normalize_host(&s.host));
        *self.token_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, token.clone(), now_ms()));
        Ok(token)
    }

    /// Forgets the cached token, after you change the token or where it comes from.
    pub fn forget_token(&self) {
        *self.token_cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    async fn read_token(&self, s: &Settings) -> Result<String, GhError> {
        if std::env::var("MW_LOG_REQUESTS").is_ok_and(|v| v == "1") {
            eprintln!("{} token read from {}", now_iso(), if s.token_source == "gh" { "GitHub CLI" } else { "the credential store" });
        }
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
    /// While you're away, checks wait at least 5 minutes. When you come back, a check that's
    /// already due runs within 15 seconds.
    pub async fn run(self: Arc<Self>) {
        loop {
            let delay = self.poll_once().await.max(1000);
            let started = now_ms();
            self.lock().next_poll_at = Some(started + delay);
            self.broadcast();
            loop {
                let wait = if self.is_away() { delay.max(AWAY_INTERVAL_MS) } else { delay };
                self.lock().next_poll_at = Some(started + wait);
                let left = started + wait - now_ms();
                if left <= 0 {
                    break;
                }
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(left.min(AWAY_LOOK_MS) as u64)) => {}
                    _ = self.wake.notified() => break,
                }
            }
        }
    }

    /// Whether you're away: the window isn't on screen and there's been no input for a while.
    fn is_away(&self) -> bool {
        if crate::idle::idle_ms() < AWAY_AFTER_MS {
            return false;
        }
        let on_screen = self
            .app
            .get_webview_window(window::MAIN)
            .is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
        !on_screen
    }

    async fn poll_once(&self) -> i64 {
        let s = {
            let mut i = self.lock();
            i.polling = true;
            i.settings.clone()
        };
        self.broadcast_polling();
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
        let mut res = self.fetch_prs(s, host, &token).await?;
        let now = now_ms();
        let mut raw = std::mem::take(&mut res.prs);
        self.add_extras(s, host, &token, &mut raw, now).await;
        let mut prs = status::annotate(raw, &res.viewer, s.ignore_bots, s.stale_days, now);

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

        let result = {
        let mut i = self.lock();
        // Flaky checks: failed and then passed on the same commit.
        let mut flaky_counts = if same && s.features.ci_details { i.state.flaky.clone() } else { BTreeMap::new() };
        let no_history = BTreeMap::new();
        let checks_seen = if s.features.ci_details {
            flaky::track(if same { &i.state.checks_seen } else { &no_history }, &mut flaky_counts, &prs, now)
        } else {
            BTreeMap::new()
        };
        flaky::apply(&mut prs, &flaky_counts);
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
            checks_seen,
            flaky: flaky_counts,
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
        (ready, delay)
        };
        if s.features.releases {
            self.track_releases(host, &token, now).await;
        }
        Ok(result)
    }

    /// Your PRs, with every field. A full check asks for everything. A light check asks only
    /// whether each PR changed, reuses the PRs that didn't, and fetches the rest by ID.
    async fn fetch_prs(&self, s: &Settings, host: &str, token: &str) -> Result<github::PrList, GhError> {
        let now = now_ms();
        let full = {
            let i = self.lock();
            i.light_unsupported || now - i.last_full_check >= FULL_CHECK_MS
        };
        if !full {
            match github::fetch_pr_light(host, token, s.include_review_requests, "check").await {
                Ok(light) => return self.fill_light(host, token, light).await,
                // An older server without the check counts gets full checks from now on.
                Err(e) if e.message.contains("doesn't exist on type") => {
                    eprintln!("Light checks aren't supported here: {e}");
                    self.lock().light_unsupported = true;
                }
                Err(e) => return Err(e),
            }
        }
        let found = github::fetch_pr_nodes(host, token, s.include_review_requests, "check").await?;
        {
            let mut i = self.lock();
            i.pr_nodes = found.nodes.iter().filter_map(|(_, n)| Some((n["id"].as_str()?.to_string(), (github::fingerprint(n), n.clone())))).collect();
            i.last_full_check = now;
        }
        Ok(github::build_pr_list(found))
    }

    /// Replaces each light node with the full node: the cached one when the fingerprint matches,
    /// or a fresh one fetched by ID.
    async fn fill_light(&self, host: &str, token: &str, light: github::PrNodes) -> Result<github::PrList, GhError> {
        let changed: Vec<String> = {
            let i = self.lock();
            let mut ids: Vec<String> = light
                .nodes
                .iter()
                .filter_map(|(_, n)| {
                    let id = n["id"].as_str()?;
                    let same = i.pr_nodes.get(id).is_some_and(|(fp, _)| *fp == github::fingerprint(n));
                    (!same).then(|| id.to_string())
                })
                .collect();
            ids.sort();
            ids.dedup();
            ids
        };
        let fetched = if changed.is_empty() { BTreeMap::new() } else { github::fetch_pr_details(host, token, &changed, "check").await? };
        let mut i = self.lock();
        for (id, n) in fetched {
            i.pr_nodes.insert(id, (github::fingerprint(&n), n));
        }
        let open: HashSet<&str> = light.nodes.iter().filter_map(|(_, n)| n["id"].as_str()).collect();
        i.pr_nodes.retain(|id, _| open.contains(id.as_str()));
        // A PR that couldn't be fetched leaves the list until the next check finds it.
        let nodes = light.nodes.iter().filter_map(|(relation, n)| Some((relation.clone(), i.pr_nodes.get(n["id"].as_str()?)?.1.clone()))).collect();
        Ok(github::build_pr_list(github::PrNodes { nodes, ..light }))
    }

    /// Adds what the PR search can't return: branch rules and how far each branch is behind
    /// its base. Both are cached, so most checks send no extra requests.
    async fn add_extras(&self, s: &Settings, host: &str, token: &str, prs: &mut [Pr], now: i64) {
        if s.features.approvals {
            let pairs: BTreeSet<(String, String)> = prs.iter().filter(|p| p.relation == "author").map(|p| (p.repo.clone(), p.base_ref.clone())).collect();
            let due: Vec<(String, String)> = {
                let i = self.lock();
                pairs.into_iter().filter(|(repo, base)| !i.rules.get(&format!("{repo}|{base}")).is_some_and(|(at, _)| now - at < RULES_TTL_MS)).collect()
            };
            // One REST request per repository and branch, a few at a time.
            let found: Vec<(String, Result<BranchRules, GhError>)> = stream::iter(due)
                .map(|(repo, base)| async move {
                    let r = github::fetch_rules(host, token, &repo, &base).await;
                    (format!("{repo}|{base}"), r)
                })
                .buffer_unordered(PARALLEL)
                .collect()
                .await;
            let mut i = self.lock();
            for (key, r) in found {
                match r {
                    Ok(r) => {
                        i.rules.insert(key, (now, r));
                    }
                    Err(e) => eprintln!("Could not read branch rules for {key}: {e}"),
                }
            }
            for p in prs.iter_mut() {
                p.rules = i.rules.get(&format!("{}|{}", p.repo, p.base_ref)).map(|(_, r)| r.clone());
            }
        }
        if s.features.conflicts {
            let due: Vec<BehindQuery> = {
                let i = self.lock();
                prs.iter()
                    .filter(|p| p.relation == "author" && !p.cross_repo && p.head_oid.is_some())
                    .filter(|p| match i.behind.get(&p.id) {
                        Some((head, at, _)) => Some(head) != p.head_oid.as_ref() || now - at >= BEHIND_TTL_MS,
                        None => true,
                    })
                    .map(|p| BehindQuery { id: p.id.clone(), repo: p.repo.clone(), base: p.base_ref.clone(), head: p.head_ref.clone() })
                    .collect()
            };
            if !due.is_empty() {
                match github::fetch_behind(host, token, &due).await {
                    Ok(found) => {
                        let mut i = self.lock();
                        for q in &due {
                            let head = prs.iter().find(|p| p.id == q.id).and_then(|p| p.head_oid.clone()).unwrap_or_default();
                            if let Some(n) = found.get(&q.id) {
                                i.behind.insert(q.id.clone(), (head, now, *n));
                            }
                        }
                    }
                    Err(e) => eprintln!("Could not compare branches: {e}"),
                }
            }
            let mut i = self.lock();
            let open: HashSet<String> = prs.iter().map(|p| p.id.clone()).collect();
            i.behind.retain(|id, _| open.contains(id));
            for p in prs.iter_mut() {
                if let Some((head, _, n)) = i.behind.get(&p.id) {
                    if Some(head) == p.head_oid.as_ref() {
                        p.behind_by = Some(*n);
                    }
                }
            }
        }
        if s.features.threads {
            // Threads change only when the PR does, so only changed PRs are asked about.
            let due: Vec<String> = {
                let i = self.lock();
                prs.iter()
                    .filter(|p| p.relation == "author" && i.threads.get(&p.id).is_none_or(|(updated, _)| updated != &p.updated_at))
                    .map(|p| p.id.clone())
                    .collect()
            };
            if !due.is_empty() {
                match github::fetch_threads(host, token, &due).await {
                    Ok(found) => {
                        let mut i = self.lock();
                        for p in prs.iter().filter(|p| due.contains(&p.id)) {
                            if let Some(list) = found.get(&p.id) {
                                i.threads.insert(p.id.clone(), (p.updated_at.clone(), list.clone()));
                            }
                        }
                    }
                    Err(e) => eprintln!("Could not read review threads: {e}"),
                }
            }
            let mut i = self.lock();
            let open: HashSet<String> = prs.iter().map(|p| p.id.clone()).collect();
            i.threads.retain(|id, _| open.contains(id));
            for p in prs.iter_mut() {
                p.threads = i.threads.get(&p.id).map(|(_, t)| t.clone()).unwrap_or_default();
            }
        }
    }

    /// Whether `target` contains `commit`, cached.
    async fn contains(&self, host: &str, token: &str, repo: &str, commit: &str, target: &str) -> bool {
        if commit == target {
            return true;
        }
        let key = format!("{repo}|{commit}|{target}");
        let cached = self.lock().contains.get(&key).copied();
        if let Some(v) = cached {
            return v;
        }
        match github::contains_commit(host, token, repo, commit, target).await {
            Ok(v) => {
                self.lock().contains.insert(key, v);
                v
            }
            Err(e) => {
                eprintln!("Could not compare {commit} with {target}: {e}");
                false
            }
        }
    }

    /// The release tracker: for each merged PR, the first release that contains it and the
    /// environments whose latest successful deployment contains it. Runs every 15 minutes.
    async fn track_releases(&self, host: &str, token: &str, now: i64) {
        let todo: Vec<MergedPr> = {
            let mut i = self.lock();
            if now - i.last_release_check < MERGED_SEARCH_MS {
                return;
            }
            i.last_release_check = now;
            i.state.merged.iter().filter(|m| m.merge_commit.is_some()).cloned().collect()
        };
        let repos: Vec<String> = todo.iter().map(|m| m.repo.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        if repos.is_empty() {
            return;
        }
        let targets = match github::fetch_release_targets(host, token, &repos).await {
            Ok(t) => t,
            Err(e) => {
                eprintln!("Could not read releases: {e}");
                return;
            }
        };
        // Each merged PR needs its own comparisons, so a few are worked out at once.
        let mut found: BTreeMap<String, (Option<String>, Vec<String>)> = BTreeMap::new();
        for chunk in todo.chunks(PARALLEL) {
            let results = futures_util::future::join_all(chunk.iter().map(|m| self.release_status(host, token, m, &targets))).await;
            found.extend(chunk.iter().zip(results).filter_map(|(m, r)| Some((m.id.clone(), r?))));
        }
        if found.is_empty() {
            return;
        }
        {
            let mut i = self.lock();
            for m in i.state.merged.iter_mut() {
                if let Some((released, deployed)) = found.get(&m.id) {
                    m.released_in = released.clone();
                    m.deployed_to = deployed.clone();
                }
            }
            self.save_state(&i);
        }
        self.broadcast();
    }

    /// The first release that contains a merged PR and the environments it's deployed to, when
    /// either changed. targets has each repository's releases and deployments.
    async fn release_status(&self, host: &str, token: &str, m: &MergedPr, targets: &BTreeMap<String, Value>) -> Option<(Option<String>, Vec<String>)> {
        let commit = m.merge_commit.as_deref()?;
        let t = targets.get(&m.repo)?;
        let mut released = m.released_in.clone();
        if released.is_none() {
            let mut releases: Vec<(String, String, String)> = t["releases"]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| !r["isDraft"].as_bool().unwrap_or(false))
                .filter_map(|r| Some((r["publishedAt"].as_str()?.to_string(), r["tagName"].as_str()?.to_string(), r["tagCommit"]["oid"].as_str()?.to_string())))
                .filter(|(published, _, _)| published.as_str() >= m.merged_at.as_str())
                .collect();
            releases.sort();
            for (_, tag, oid) in releases {
                if self.contains(host, token, &m.repo, commit, &oid).await {
                    released = Some(tag);
                    break;
                }
            }
        }
        // The newest successful deployment to each environment, made after the merge.
        let mut latest: BTreeMap<String, (String, String)> = BTreeMap::new();
        for d in t["deployments"]["nodes"].as_array().into_iter().flatten() {
            let (Some(env), Some(oid), Some(at)) = (d["environment"].as_str(), d["commitOid"].as_str(), d["createdAt"].as_str()) else { continue };
            if d["latestStatus"]["state"] != "SUCCESS" || at < m.merged_at.as_str() {
                continue;
            }
            if latest.get(env).is_none_or(|(prev, _)| at > prev.as_str()) {
                latest.insert(env.to_string(), (at.to_string(), oid.to_string()));
            }
        }
        let mut deployed = m.deployed_to.clone();
        for (env, (_, oid)) in latest {
            if !deployed.contains(&env) && self.contains(host, token, &m.repo, commit, &oid).await {
                deployed.push(env);
            }
        }
        (released != m.released_in || deployed != m.deployed_to).then_some((released, deployed))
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
                .filter(|e| !i.settings.muted_repos.contains(&e.repo))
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
            let title = format!("{} on {}", plural(wanted.len(), "update"), plural(prs.len(), "PR"));
            self.show("summary", &title, &body.join("\n"), only_pr(&wanted), None);
            return;
        }
        for e in &wanted {
            let (title, body) = diff::describe(e, &people);
            self.show(&e.kind, &title, &body, Some(e.pr_id.clone()), diff::quote(e));
        }
    }

    /// Shows one notification: a pop-up card, or a system notification when pop-ups are off or
    /// the system is busy, such as during a presentation. quote is the comment's text, if any.
    fn show(&self, kind: &str, title: &str, body: &str, pr_id: Option<String>, quote: Option<String>) {
        let (use_popup, card) = {
            let i = self.lock();
            let pr = pr_id.as_ref().and_then(|id| i.data.prs.iter().find(|p| &p.id == id));
            // A PR that just turned ready gets a merge button, when it's yours to merge.
            let merge_label = pr
                .filter(|p| kind == "ready_to_merge" && p.relation == "author" && p.viewer_can_update && !p.is_draft)
                .and_then(|p| pick_merge_method(p, None))
                .map(|m| popup::merge_label(&m).to_string());
            let card = Card {
                kind: kind.to_string(),
                title: title.to_string(),
                body: body.to_string(),
                pr_id: pr_id.clone(),
                url: pr.map(|p| p.url.clone()),
                merge_label,
                quote: quote.clone(),
                ..Default::default()
            };
            (i.settings.popup_notifications, card)
        };
        if use_popup && popup::system_allows_popups() {
            self.popups.push(&self.app, card);
        } else {
            // A system notification has no room for a separate quote, so it leads the body.
            let body = match &quote {
                Some(q) => format!("\u{201c}{q}\u{201d}\n{body}"),
                None => body.to_string(),
            };
            self.notifier.show(&self.app, title, &body, pr_id);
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
        self.show("summary", &title, &body.join("\n"), only_pr(&queue), None);
    }

    /// MW_TEST_NOTIFICATION=1 sends one notification about the first PR, to test how it looks and
    /// what a click does. MW_TEST_NOTIFICATION=ready sends a "ready to merge" one about your first
    /// PR, with a merge button when you could merge it.
    pub fn send_test_notification(&self, ready: bool) {
        let pr = {
            let i = self.lock();
            let mut list = i.data.prs.iter();
            if ready { list.find(|p| p.relation == "author").cloned() } else { list.next().cloned() }
        };
        let Some(pr) = pr else { return };
        if ready {
            self.show("ready_to_merge", &format!("Ready to merge: {}#{}", pr.repo, pr.number), &pr.title, Some(pr.id), None);
        } else {
            // Quotes the PR's latest comment, to show how comment text looks.
            let quote = pr.comments.last().map(|c| github::shorten(&c.body, 160)).filter(|q| !q.is_empty());
            self.show("test", "Test notification from Mergewatch", &format!("Select this to open {} #{} in Mergewatch.", pr.repo, pr.number), Some(pr.id), quote);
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
        // A PR you've seen needs no notifications waiting in the notification center or on screen.
        self.notifier.dismiss(pr_id);
        self.popups.remove_pr(&self.app, pr_id);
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
        self.popups.clear(&self.app);
        {
            let mut i = self.lock();
            i.state.activity.clear();
            i.state.unread.clear();
            self.save_state(&i);
        }
        self.update_tray();
        self.broadcast();
    }

    /// Mutes or unmutes notifications from a repository.
    pub fn mute_repo(&self, repo: &str, muted: bool) {
        let Some(repo) = settings::clean_repo(repo) else { return };
        let next = {
            let mut i = self.lock();
            i.settings.muted_repos.retain(|r| r != &repo);
            if muted {
                i.settings.muted_repos.push(repo);
            }
            i.settings.clone()
        };
        self.save_settings_file(&next);
        self.update_tray();
        self.broadcast();
    }

    pub fn save_views(&self, views: &Value) -> Value {
        let next = {
            let mut i = self.lock();
            i.settings.saved_views = settings::sanitize_views(views);
            i.settings.clone()
        };
        self.save_settings_file(&next);
        self.broadcast();
        serde_json::to_value(&next.saved_views).unwrap_or(Value::Null)
    }

    /// Details for each failed check on a PR: for GitHub Actions jobs, the step that failed and
    /// the useful part of its log.
    pub async fn check_details(&self, pr_id: &str) -> Value {
        let (pr, s) = {
            let i = self.lock();
            (i.data.prs.iter().find(|p| p.id == pr_id).cloned(), i.settings.clone())
        };
        let Some(pr) = pr else { return json!({ "ok": false, "error": "That pull request is no longer in the list." }) };
        let host = github::normalize_host(&s.host);
        let token = match self.token(&s).await {
            Ok(t) => t,
            Err(e) => return json!({ "ok": false, "error": e.message }),
        };
        let mut checks = Vec::new();
        for c in &pr.failed_checks {
            let mut v = json!({ "name": c.name, "url": c.url, "runId": c.run_id, "jobId": c.job_id, "flaky": c.flaky });
            if let Some(job) = c.job_id {
                let cached = self.lock().jobs.get(&job).cloned();
                let details = match cached {
                    Some(d) => Ok(d),
                    None => github::job_details(&host, &token, &pr.repo, job).await,
                };
                match details {
                    Ok(d) => {
                        for k in ["step", "excerpt", "logAvailable", "runAttempt"] {
                            v[k] = d[k].clone();
                        }
                        let mut i = self.lock();
                        if i.jobs.len() >= MAX_JOB_CACHE {
                            i.jobs.clear();
                        }
                        i.jobs.insert(job, d);
                    }
                    Err(e) => v["error"] = json!(e.message),
                }
            }
            checks.push(v);
        }
        self.broadcast(); // Updates the request counts in Settings.
        json!({ "ok": true, "checks": checks })
    }

    /// Your merged, opened, and reviewed PRs since a date (YYYY-MM-DD), for the standup summary.
    pub async fn standup(&self, since: &str) -> Value {
        let valid = since.len() == 10 && chrono::NaiveDate::parse_from_str(since, "%Y-%m-%d").is_ok();
        if !valid {
            return json!({ "ok": false, "error": "Invalid date." });
        }
        let (s, viewer) = {
            let i = self.lock();
            (i.settings.clone(), i.data.viewer.clone())
        };
        let Some(viewer) = viewer else { return json!({ "ok": false, "error": "Pull requests have not loaded yet. Try again in a moment." }) };
        let host = github::normalize_host(&s.host);
        let result = match self.token(&s).await {
            Ok(token) => github::standup(&host, &token, &viewer, since).await,
            Err(e) => Err(e),
        };
        self.broadcast();
        match result {
            Ok(data) => json!({ "ok": true, "data": data }),
            Err(e) => json!({ "ok": false, "error": e.message }),
        }
    }

    /// People GitHub suggests as reviewers for a PR, for the Add reviewers dialog.
    pub async fn suggest_reviewers(&self, pr_id: &str) -> Value {
        let s = self.lock().settings.clone();
        let host = github::normalize_host(&s.host);
        let result = match self.token(&s).await {
            Ok(token) => github::suggested_reviewers(&host, &token, pr_id).await,
            Err(e) => Err(e),
        };
        match result {
            Ok(list) => json!({ "ok": true, "people": list.into_iter().map(|(login, name)| json!({ "login": login, "name": name })).collect::<Vec<_>>() }),
            Err(e) => json!({ "ok": false, "error": e.message }),
        }
    }

    /// Runs one change on a PR in the current list on GitHub, then checks again.
    pub async fn change_pr(&self, pr_id: &str, action: PrChange) -> Value {
        let (pr, s, viewer) = {
            let mut i = self.lock();
            let Some(pr) = i.data.prs.iter().find(|p| p.id == pr_id).cloned() else {
                return json!({ "ok": false, "error": "That pull request is no longer in the list." });
            };
            let own_only = !matches!(action, PrChange::Rerun(_) | PrChange::ResolveThread(_) | PrChange::Review { .. } | PrChange::ReplyThread { .. });
            if own_only && (pr.relation != "author" || !pr.viewer_can_update) {
                return json!({ "ok": false, "error": "You can change only your own pull requests." });
            }
            let viewer = i.data.viewer.clone().unwrap_or_default();
            let allowed = match &action {
                // GitHub doesn't let you review your own PR, and asking for changes needs a reason.
                PrChange::Review { event, body } => {
                    pr.author != viewer
                        && body.len() <= 65_536
                        && match event.as_str() {
                            "APPROVE" => true,
                            "REQUEST_CHANGES" | "COMMENT" => !body.trim().is_empty(),
                            _ => false,
                        }
                }
                PrChange::Rerun(run) => pr.failed_checks.iter().any(|c| c.run_id == Some(*run)),
                PrChange::ResolveThread(id) => pr.threads.iter().any(|t| &t.id == id && t.viewer_can_resolve),
                PrChange::ReplyThread { thread, body } => pr.threads.iter().any(|t| &t.id == thread) && !body.trim().is_empty() && body.len() <= 65_536,
                PrChange::Merge(method) => !pr.is_draft && pick_merge_method(&pr, method.as_deref()).is_some(),
                PrChange::AutoMerge { enable: true, method } => pr.auto_merge_allowed && pick_merge_method(&pr, method.as_deref()).is_some(),
                PrChange::AutoMerge { enable: false, .. } => pr.auto_merge.is_some(),
                PrChange::AddReviewers(names) => github::reviewer_lists(names).is_some(),
                PrChange::Retarget(base) => !base.is_empty() && base.len() <= 200 && !base.contains("..") && base.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c)),
                _ => true,
            };
            if !allowed {
                return json!({ "ok": false, "error": "That change doesn't apply to this pull request." });
            }
            if i.changing {
                return json!({ "ok": false, "error": "Another change is still in progress." });
            }
            i.changing = true;
            (pr, i.settings.clone(), viewer)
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
                PrChange::UpdateBranch => {
                    github::update_branch(&host, &token, &pr.repo, pr.number, pr.head_oid.as_deref()).await?;
                    // The branch moves, so compare again on the next check.
                    self.lock().behind.remove(&pr.id);
                    Ok(json!({}))
                }
                PrChange::Retarget(base) => {
                    github::retarget(&host, &token, &pr.id, &base).await?;
                    self.lock().behind.remove(&pr.id);
                    Ok(json!({ "base": base }))
                }
                PrChange::ResolveThread(id) => {
                    github::resolve_thread(&host, &token, &id).await?;
                    // Hide it right away; the next check confirms.
                    // Resolving doesn't always change the PR's update time, so ask again next check.
                    {
                        let mut i = self.lock();
                        i.threads.remove(&pr.id);
                        if let Some(p) = i.data.prs.iter_mut().find(|p| p.id == pr.id) {
                            p.threads.retain(|t| t.id != id);
                        }
                    }
                    Ok(json!({}))
                }
                PrChange::Rerun(run) => {
                    github::rerun_failed(&host, &token, &pr.repo, run).await?;
                    Ok(json!({}))
                }
                PrChange::Review { event, body } => {
                    github::submit_review(&host, &token, &pr.id, &event, &body, pr.head_oid.as_deref()).await?;
                    Ok(json!({ "event": event }))
                }
                PrChange::ReplyThread { thread, body } => {
                    github::reply_thread(&host, &token, &thread, &body).await?;
                    // Show the reply right away; the next check confirms.
                    {
                        let mut i = self.lock();
                        i.threads.remove(&pr.id);
                        if let Some(t) = i.data.prs.iter_mut().find(|p| p.id == pr.id).and_then(|p| p.threads.iter_mut().find(|t| t.id == thread)) {
                            t.last_author = viewer.clone();
                            t.last_at = now_iso();
                            t.replies += 1;
                        }
                    }
                    Ok(json!({}))
                }
                PrChange::Merge(method) => {
                    let method = pick_merge_method(&pr, method.as_deref()).unwrap_or_default();
                    github::merge_pr(&host, &token, &pr.id, &method, pr.head_oid.as_deref()).await?;
                    self.popups.remove_pr(&self.app, &pr.id);
                    Ok(json!({ "method": method }))
                }
                PrChange::AutoMerge { enable, method } => {
                    let method = pick_merge_method(&pr, method.as_deref()).unwrap_or_default();
                    github::set_auto_merge(&host, &token, &pr.id, enable.then_some(method.as_str())).await?;
                    Ok(json!({ "enabled": enable, "method": method }))
                }
                PrChange::AddReviewers(names) => {
                    let (users, teams) = github::reviewer_lists(&names).unwrap_or_default();
                    github::add_reviewers(&host, &token, &pr.repo, pr.number, &users, &teams).await?;
                    Ok(json!({ "reviewers": names }))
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
    UpdateBranch,
    Retarget(String),
    ResolveThread(String),
    Rerun(i64),
    /// event: APPROVE, REQUEST_CHANGES, or COMMENT.
    Review { event: String, body: String },
    ReplyThread { thread: String, body: String },
    /// The method: MERGE, SQUASH, or REBASE. None picks one, as pick_merge_method does.
    Merge(Option<String>),
    AutoMerge { enable: bool, method: Option<String> },
    /// Logins, and teams as "org/team".
    AddReviewers(Vec<String>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_method_prefers_the_asked_then_your_last_then_the_first() {
        let pr = Pr { merge_methods: vec!["MERGE".into(), "SQUASH".into()], default_merge_method: Some("SQUASH".into()), ..Default::default() };
        assert_eq!(pick_merge_method(&pr, None).as_deref(), Some("SQUASH"));
        assert_eq!(pick_merge_method(&pr, Some("MERGE")).as_deref(), Some("MERGE"));
        assert_eq!(pick_merge_method(&pr, Some("REBASE")), None);
        let stale = Pr { default_merge_method: Some("REBASE".into()), ..pr };
        assert_eq!(pick_merge_method(&stale, None).as_deref(), Some("MERGE"));
        assert_eq!(pick_merge_method(&Pr::default(), None), None);
    }
}
