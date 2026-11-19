//! Settings, saved as JSON in the app's data folder. A personal access token is kept in the
//! system's credential store (Windows Credential Manager, macOS Keychain, or the Secret
//! Service on Linux), never in the settings file.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const MIN_INTERVAL: i64 = 10;
pub const MAX_INTERVAL: i64 = 3600;
const KEYRING_SERVICE: &str = "dev.mergewatch.app";
const KEYRING_USER: &str = "github-token";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Notify {
    pub review_requests: bool,
    pub ready_to_merge: bool,
    pub comments: bool,
    pub review_comments: bool,
    pub approved: bool,
    pub changes_requested: bool,
    pub ci_failures: bool,
    pub conflicts: bool,
    pub stale: bool,
    pub closed: bool,
}

impl Default for Notify {
    fn default() -> Self {
        Notify {
            review_requests: true,
            ready_to_merge: true,
            comments: true,
            review_comments: true,
            approved: true,
            changes_requested: true,
            ci_failures: true,
            conflicts: true,
            stale: true,
            closed: true,
        }
    }
}

impl Notify {
    /// Whether a notification setting, by its camelCase name, is on.
    pub fn wants(&self, key: &str) -> bool {
        match key {
            "reviewRequests" => self.review_requests,
            "readyToMerge" => self.ready_to_merge,
            "comments" => self.comments,
            "reviewComments" => self.review_comments,
            "approved" => self.approved,
            "changesRequested" => self.changes_requested,
            "ciFailures" => self.ci_failures,
            "conflicts" => self.conflicts,
            "stale" => self.stale,
            "closed" => self.closed,
            _ => true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct QuietHours {
    pub enabled: bool,
    pub start: String,
    pub end: String,
    pub weekends: bool,
}

impl Default for QuietHours {
    fn default() -> Self {
        QuietHours { enabled: false, start: "18:00".into(), end: "08:00".into(), weekends: true }
    }
}

/// Optional features. Each can be turned off in Settings. The ones that add little for most
/// people, or need setup, start off.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Features {
    /// Branches behind their base, merge conflicts, and the Update branch button.
    pub conflicts: bool,
    /// Unresolved review threads and the Comments view.
    pub threads: bool,
    /// Failed check logs, Re-run failed jobs, and flaky check detection.
    pub ci_details: bool,
    pub standup: bool,
    pub blocked_on: bool,
    /// Approval progress against branch rules, and code owners.
    pub approvals: bool,
    pub since_review: bool,
    pub stacked: bool,
    pub quick_switcher: bool,
    pub releases: bool,
}

impl Default for Features {
    fn default() -> Self {
        Features {
            conflicts: true,
            threads: true,
            ci_details: true,
            standup: true,
            blocked_on: true,
            approvals: true,
            since_review: true,
            stacked: true,
            quick_switcher: true,
            releases: false,
        }
    }
}

/// A custom tab in the PR list. Empty lists match everything.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedView {
    pub id: String,
    pub name: String,
    pub repos: Vec<String>,
    pub labels: Vec<String>,
    pub authors: Vec<String>,
    pub text: String,
}

pub const DEFAULT_SHORTCUT: &str = "Ctrl+Shift+Alt+M";

/// Analytics blocks: order, hidden blocks, and width overrides. Empty means the default layout.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    pub sizes: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub host: String,
    /// "gh" for GitHub CLI, "pat" for a personal access token.
    pub token_source: String,
    pub interval_seconds: i64,
    pub include_review_requests: bool,
    pub ignore_bots: bool,
    pub notify: Notify,
    /// Show notifications as Mergewatch's own pop-ups in the corner of the screen. Off uses the
    /// system's notifications.
    pub popup_notifications: bool,
    pub stale_days: i64,
    /// How long merged PRs stay in the Merged list, from 1 to 7 days.
    pub merged_days: i64,
    pub quiet_hours: QuietHours,
    pub start_at_login: bool,
    pub close_to_tray: bool,
    pub show_rankings: bool,
    pub analytics_layout: Layout,
    pub features: Features,
    pub saved_views: Vec<SavedView>,
    /// Repositories (owner/name) that send no notifications.
    pub muted_repos: Vec<String>,
    /// The global shortcut that opens the quick switcher, such as "Ctrl+Shift+Alt+M".
    pub switcher_shortcut: String,
    /// "system", "light", or "dark".
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            host: "github.com".into(),
            token_source: "gh".into(),
            interval_seconds: 60,
            include_review_requests: true,
            ignore_bots: true,
            notify: Notify::default(),
            popup_notifications: true,
            stale_days: 3,
            merged_days: 1,
            quiet_hours: QuietHours::default(),
            start_at_login: false,
            close_to_tray: true,
            show_rankings: true,
            analytics_layout: Layout::default(),
            features: Features::default(),
            saved_views: Vec::new(),
            muted_repos: Vec::new(),
            switcher_shortcut: DEFAULT_SHORTCUT.into(),
            theme: "system".into(),
        }
    }
}

fn clean_text(v: &Value, max: usize) -> String {
    v.as_str().unwrap_or("").trim().chars().filter(|c| !c.is_control()).take(max).collect()
}

fn clean_list(v: &Value, max_items: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in v.as_array().into_iter().flatten() {
        let s = clean_text(s, 100);
        if !s.is_empty() && !out.contains(&s) && out.len() < max_items {
            out.push(s);
        }
    }
    out
}

/// Keeps up to 20 views with a short ID made of letters and digits, and a name.
pub fn sanitize_views(input: &Value) -> Vec<SavedView> {
    let mut out: Vec<SavedView> = Vec::new();
    for v in input.as_array().into_iter().flatten() {
        let id = clean_text(&v["id"], 16);
        let name = clean_text(&v["name"], 40);
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) || name.is_empty() || out.iter().any(|x| x.id == id) {
            continue;
        }
        out.push(SavedView {
            id,
            name,
            repos: clean_list(&v["repos"], 50),
            labels: clean_list(&v["labels"], 50),
            authors: clean_list(&v["authors"], 50),
            text: clean_text(&v["text"], 100),
        });
        if out.len() == 20 {
            break;
        }
    }
    out
}

/// A repository name such as "owner/name", or None.
pub fn clean_repo(v: &str) -> Option<String> {
    let v = v.trim();
    let ok = v.len() <= 140 && v.split('/').count() == 2 && v.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c));
    ok.then(|| v.to_string())
}

/// One of the themes, or None.
pub fn clean_theme(v: &str) -> Option<String> {
    matches!(v, "system" | "light" | "dark").then(|| v.to_string())
}

/// Keys joined with +, such as "Ctrl+Shift+Alt+M". The shortcut module checks it fully.
fn clean_shortcut(v: &Value, fallback: &str) -> String {
    let s = clean_text(v, 40);
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '+') { s } else { fallback.to_string() }
}

fn valid_time(v: &str, fallback: &str) -> String {
    if crate::quiet::to_minutes(v).is_some() && v.len() == 5 { v.to_string() } else { fallback.to_string() }
}

/// Keeps only block IDs made of lowercase letters and dashes, and widths of half or full.
pub fn sanitize_layout(input: &Value) -> Layout {
    let id = |v: &str| {
        let mut chars = v.chars();
        v.len() <= 31 && chars.next().is_some_and(|c| c.is_ascii_lowercase()) && chars.all(|c| c.is_ascii_lowercase() || c == '-')
    };
    let list = |v: &Value| {
        let mut out: Vec<String> = Vec::new();
        for s in v.as_array().into_iter().flatten().filter_map(Value::as_str) {
            if id(s) && !out.iter().any(|x| x == s) && out.len() < 40 {
                out.push(s.to_string());
            }
        }
        out
    };
    let mut sizes = BTreeMap::new();
    for (k, v) in input["sizes"].as_object().into_iter().flatten() {
        if let Some(size) = v.as_str().filter(|s| *s == "half" || *s == "full") {
            if id(k) {
                sizes.insert(k.clone(), size.to_string());
            }
        }
    }
    Layout { order: list(&input["order"]), hidden: list(&input["hidden"]), sizes }
}

fn bool_or(v: &Value, fallback: bool) -> bool {
    v.as_bool().unwrap_or(fallback)
}

/// Applies changes from the settings form. Returns the new settings and, when the form changed
/// the token, what to do with it: Some("") removes it, Some(token) saves it.
pub fn apply_form(current: &Settings, input: &Value) -> (Settings, Option<String>) {
    let mut notify = current.notify.clone();
    if let Some(map) = input["notify"].as_object() {
        let mut as_json = serde_json::to_value(&notify).unwrap_or(json!({}));
        for (k, v) in map {
            if let Some(b) = v.as_bool() {
                as_json[k] = json!(b);
            }
        }
        notify = serde_json::from_value(as_json).unwrap_or_default();
    }
    let mut features = current.features.clone();
    if let Some(map) = input["features"].as_object() {
        let mut as_json = serde_json::to_value(&features).unwrap_or(json!({}));
        for (k, v) in map {
            if let (Some(b), true) = (v.as_bool(), as_json.get(k).is_some()) {
                as_json[k] = json!(b);
            }
        }
        features = serde_json::from_value(as_json).unwrap_or_default();
    }
    let muted_repos = match input["mutedRepos"].as_array() {
        Some(list) => list.iter().filter_map(Value::as_str).filter_map(clean_repo).take(200).collect(),
        None => current.muted_repos.clone(),
    };
    let q = &input["quietHours"];
    let quiet = QuietHours {
        enabled: bool_or(&q["enabled"], current.quiet_hours.enabled),
        start: valid_time(q["start"].as_str().unwrap_or(&current.quiet_hours.start), "18:00"),
        end: valid_time(q["end"].as_str().unwrap_or(&current.quiet_hours.end), "08:00"),
        weekends: bool_or(&q["weekends"], current.quiet_hours.weekends),
    };
    let interval = input["intervalSeconds"].as_f64().map(|v| v.round() as i64).unwrap_or(current.interval_seconds);
    let stale = input["staleDays"].as_f64().map(|v| v.round() as i64).unwrap_or(current.stale_days);
    let merged_days = input["mergedDays"].as_f64().map(|v| v.round() as i64).unwrap_or(current.merged_days);
    let host = input["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).unwrap_or("github.com");
    let next = Settings {
        host: host.to_string(),
        token_source: if input["tokenSource"].as_str() == Some("pat") { "pat".into() } else { "gh".into() },
        interval_seconds: interval.clamp(MIN_INTERVAL, MAX_INTERVAL),
        include_review_requests: bool_or(&input["includeReviewRequests"], current.include_review_requests),
        ignore_bots: bool_or(&input["ignoreBots"], current.ignore_bots),
        notify,
        popup_notifications: bool_or(&input["popupNotifications"], current.popup_notifications),
        stale_days: stale.clamp(0, 60),
        merged_days: merged_days.clamp(1, 7),
        quiet_hours: quiet,
        start_at_login: bool_or(&input["startAtLogin"], current.start_at_login),
        close_to_tray: bool_or(&input["closeToTray"], current.close_to_tray),
        show_rankings: bool_or(&input["showRankings"], current.show_rankings),
        analytics_layout: current.analytics_layout.clone(),
        features,
        saved_views: current.saved_views.clone(),
        muted_repos,
        switcher_shortcut: clean_shortcut(&input["switcherShortcut"], &current.switcher_shortcut),
        theme: current.theme.clone(),
    };
    let token = if bool_or(&input["clearToken"], false) {
        Some(String::new())
    } else {
        input["token"].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
    };
    (next, token)
}

/// Settings as the window sees them. The token itself never leaves this process.
pub fn public_view(s: &Settings, has_token: bool) -> Value {
    let mut v = serde_json::to_value(s).unwrap_or(json!({}));
    v["hasToken"] = json!(has_token);
    v["encryptionAvailable"] = json!(true);
    v["minInterval"] = json!(MIN_INTERVAL);
    v["maxInterval"] = json!(MAX_INTERVAL);
    v
}

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| e.to_string())
}

pub fn read_token() -> Option<String> {
    entry().ok()?.get_password().ok().filter(|t| !t.is_empty())
}

/// Saves the token, or removes it when the token is empty.
pub fn write_token(token: &str) -> Result<(), String> {
    let e = entry()?;
    if token.is_empty() {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    } else {
        e.set_password(token).map_err(|err| err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_defaults_to_system_and_survives_the_form() {
        assert_eq!(Settings::default().theme, "system");
        assert_eq!(clean_theme("dark").as_deref(), Some("dark"));
        assert_eq!(clean_theme("solarized"), None);
        let current = Settings { theme: "light".into(), ..Default::default() };
        let (next, _) = apply_form(&current, &json!({ "theme": "dark" }));
        assert_eq!(next.theme, "light", "the form doesn't change the theme; set_theme does");
    }

    #[test]
    fn form_values_are_clamped_and_cleaned() {
        let (s, token) = apply_form(&Settings::default(), &json!({
            "host": "  github.example.edu ", "tokenSource": "pat", "token": " abc ",
            "intervalSeconds": 2, "staleDays": 99, "mergedDays": 30,
            "quietHours": { "enabled": true, "start": "25:00", "end": "07:30" },
            "notify": { "approved": false }
        }));
        assert_eq!(s.host, "github.example.edu");
        assert_eq!(s.token_source, "pat");
        assert_eq!(s.interval_seconds, MIN_INTERVAL);
        assert_eq!(s.stale_days, 60);
        assert_eq!(s.merged_days, 7);
        assert_eq!(Settings::default().merged_days, 1);
        assert_eq!(s.quiet_hours.start, "18:00");
        assert_eq!(s.quiet_hours.end, "07:30");
        assert!(!s.notify.approved && s.notify.comments);
        assert!(s.notify.review_requests && s.notify.ready_to_merge && s.popup_notifications);
        // Settings saved before these switches existed turn them on.
        let old: Settings = serde_json::from_value(json!({ "notify": { "comments": false } })).unwrap();
        assert!(old.notify.review_requests && !old.notify.comments && old.popup_notifications);
        assert!(!apply_form(&s, &json!({ "popupNotifications": false })).0.popup_notifications);
        assert_eq!(token.as_deref(), Some("abc"));
        assert_eq!(apply_form(&s, &json!({ "clearToken": true })).1.as_deref(), Some(""));
    }

    #[test]
    fn layout_keeps_only_known_shapes() {
        let l = sanitize_layout(&json!({
            "order": ["summary", "Bad ID", "summary", "heat"], "hidden": ["load", 5],
            "sizes": { "trend": "full", "x": "huge", "Bad": "half" }
        }));
        assert_eq!(l.order, vec!["summary", "heat"]);
        assert_eq!(l.hidden, vec!["load"]);
        assert_eq!(l.sizes, BTreeMap::from([("trend".to_string(), "full".to_string())]));
    }

    #[test]
    fn features_merge_and_extras_start_off() {
        let d = Settings::default();
        assert!(d.features.threads && d.features.quick_switcher);
        assert!(!d.features.releases);
        assert!(d.include_review_requests);
        let (s, _) = apply_form(&d, &json!({
            "features": { "threads": false, "releases": true, "bogus": true },
            "mutedRepos": ["o/r", "bad repo", "o/r/x"], "switcherShortcut": "Ctrl+Alt+K"
        }));
        assert!(!s.features.threads && s.features.releases && s.features.conflicts);
        assert_eq!(s.muted_repos, vec!["o/r"]);
        assert_eq!(s.switcher_shortcut, "Ctrl+Alt+K");
        let (s2, _) = apply_form(&s, &json!({ "switcherShortcut": "Ctrl+<script>" }));
        assert_eq!(s2.switcher_shortcut, "Ctrl+Alt+K");
        assert_eq!(s2.muted_repos, vec!["o/r"]); // Unchanged when the form leaves it out.
    }

    #[test]
    fn views_are_cleaned() {
        let v = sanitize_views(&json!([
            { "id": "a1", "name": " Firmware ", "repos": ["o/fw", "o/fw", ""], "labels": [], "text": "x" },
            { "id": "a1", "name": "Duplicate" },
            { "id": "bad id", "name": "Bad" },
            { "id": "b2", "name": "" }
        ]));
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].name, "Firmware");
        assert_eq!(v[0].repos, vec!["o/fw"]);
    }
}
