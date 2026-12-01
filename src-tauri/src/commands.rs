//! Commands the window calls, through the window.api object that src/bridge.js provides.

use crate::engine::{Engine, PrChange};
use crate::settings::{self, Settings};
use crate::{branches, github, shortcut, store};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{AppHandle, State};

type Eng<'a> = State<'a, Arc<Engine>>;

#[tauri::command]
pub async fn get_state(engine: Eng<'_>) -> Result<Value, String> {
    Ok(engine.snapshot_for_window())
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, engine: Eng<'_>, input: Value) -> Result<Value, String> {
    let current = engine.lock().settings.clone();
    let (next, token) = settings::apply_form(&current, &input);
    if let Some(token) = token {
        settings::write_token(&token)?;
    }
    let has_token = settings::read_token().is_some();
    engine.forget_token();
    apply_start_at_login(&app, next.start_at_login);
    let mut next = next;
    // An unusable shortcut keeps the one that worked, and Settings says why.
    let shortcut_error = shortcut::apply(&app, &next).err();
    if shortcut_error.is_some() && next.switcher_shortcut != current.switcher_shortcut {
        next.switcher_shortcut = current.switcher_shortcut.clone();
        let _ = shortcut::apply(&app, &next);
    }
    let host_changed = github::normalize_host(&next.host) != github::normalize_host(&current.host);
    {
        let mut i = engine.lock();
        // A longer Merged window needs a new search to fill in older merges.
        if next.merged_days != current.merged_days {
            i.last_merged_search = 0;
        }
        if next.features.releases && !current.features.releases {
            i.last_release_check = 0;
        }
        // The next check is a full one, in case the host or the lists it searches changed.
        i.last_full_check = 0;
        i.settings = next.clone();
        i.has_token = has_token;
        if host_changed {
            i.data = Default::default();
        }
    }
    engine.save_settings_file(&next);
    engine.update_tray();
    engine.poll_now();
    let mut view = settings::public_view(&next, has_token);
    view["shortcutError"] = json!(shortcut_error);
    Ok(view)
}

#[tauri::command]
pub async fn mute_repo(engine: Eng<'_>, repo: String, muted: bool) -> Result<(), String> {
    engine.mute_repo(&repo, muted);
    Ok(())
}

#[tauri::command]
pub async fn save_views(engine: Eng<'_>, views: Value) -> Result<Value, String> {
    Ok(engine.save_views(&views))
}

#[tauri::command]
pub async fn check_details(engine: Eng<'_>, pr_id: String) -> Result<Value, String> {
    Ok(engine.check_details(&pr_id).await)
}

#[tauri::command]
pub async fn standup(engine: Eng<'_>, since: String) -> Result<Value, String> {
    Ok(engine.standup(&since).await)
}

#[tauri::command]
pub async fn update_branch(engine: Eng<'_>, pr_id: String) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::UpdateBranch).await)
}

#[tauri::command]
pub async fn retarget(engine: Eng<'_>, pr_id: String, base: String) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::Retarget(base)).await)
}

#[tauri::command]
pub async fn resolve_thread(engine: Eng<'_>, pr_id: String, thread_id: String) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::ResolveThread(thread_id)).await)
}

/// Saves the theme ("system", "light", or "dark") and applies it to the window's title bar.
#[tauri::command]
pub async fn set_theme(app: AppHandle, engine: Eng<'_>, theme: String) -> Result<String, String> {
    use tauri::Manager;
    let theme = settings::clean_theme(&theme).ok_or("Unknown theme.")?;
    let next = {
        let mut i = engine.lock();
        i.settings.theme = theme.clone();
        i.settings.clone()
    };
    engine.save_settings_file(&next);
    if let Some(w) = app.get_webview_window(crate::window::MAIN) {
        let _ = w.set_theme(crate::window::native_theme(&theme));
    }
    Ok(theme)
}

#[tauri::command]
pub async fn submit_review(engine: Eng<'_>, pr_id: String, event: String, body: Option<String>) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::Review { event, body: body.unwrap_or_default() }).await)
}

/// Merges one of your PRs. method: MERGE, SQUASH, or REBASE; none picks the one you used last.
#[tauri::command]
pub async fn merge_pr(engine: Eng<'_>, pr_id: String, method: Option<String>) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::Merge(method)).await)
}

/// Turns auto-merge on, with a method, or off.
#[tauri::command]
pub async fn set_auto_merge(engine: Eng<'_>, pr_id: String, enable: bool, method: Option<String>) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::AutoMerge { enable, method }).await)
}

#[tauri::command]
pub async fn add_reviewers(engine: Eng<'_>, pr_id: String, reviewers: Vec<String>) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::AddReviewers(reviewers)).await)
}

#[tauri::command]
pub async fn suggest_reviewers(engine: Eng<'_>, pr_id: String) -> Result<Value, String> {
    Ok(engine.suggest_reviewers(&pr_id).await)
}

#[tauri::command]
pub async fn reply_thread(engine: Eng<'_>, pr_id: String, thread_id: String, body: String) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::ReplyThread { thread: thread_id, body }).await)
}

// ---------- Notification pop-up ----------

/// The cards to show and the theme, for a pop-up window that just loaded.
#[tauri::command]
pub fn popup_ready(engine: Eng<'_>) -> Value {
    json!({ "cards": engine.popups.current(), "theme": engine.lock().settings.theme })
}

/// Fits the pop-up window to its cards. height is in logical pixels.
#[tauri::command]
pub fn popup_resize(app: AppHandle, height: f64) {
    crate::popup::place(&app, height);
}

#[tauri::command]
pub fn popup_dismiss(app: AppHandle, engine: Eng<'_>, id: u64) {
    engine.popups.dismiss(&app, id);
}

/// Opens the app from a pop-up card, at the PR it's about.
#[tauri::command]
pub fn popup_open(engine: Eng<'_>, pr_id: Option<String>) {
    engine.open_from_notification(pr_id);
}

#[tauri::command]
pub async fn rerun_failed(engine: Eng<'_>, pr_id: String, run_id: i64) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::Rerun(run_id)).await)
}

/// Puts the window away after the quick switcher was used from another app: closes it to the
/// tray, or minimizes it when the app doesn't keep running in the tray.
#[tauri::command]
pub fn hide_window(app: AppHandle, engine: Eng<'_>) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window(crate::window::MAIN) {
        if engine.lock().settings.close_to_tray {
            let _ = w.close();
        } else {
            let _ = w.minimize();
        }
    }
}

fn apply_start_at_login(app: &AppHandle, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let launcher = app.autolaunch();
    let result = if enabled { launcher.enable() } else if launcher.is_enabled().unwrap_or(false) { launcher.disable() } else { Ok(()) };
    if let Err(e) = result {
        eprintln!("Could not update start at sign-in: {e}");
    }
}

#[tauri::command]
pub async fn test_connection(engine: Eng<'_>, input: Value) -> Result<Value, String> {
    let mut trial: Settings = engine.lock().settings.clone();
    if let Some(h) = input["host"].as_str() {
        trial.host = h.to_string();
    }
    trial.token_source = if input["tokenSource"].as_str() == Some("pat") { "pat".into() } else { "gh".into() };
    let typed = input["token"].as_str().map(str::trim).filter(|t| !t.is_empty() && trial.token_source == "pat");
    let token = match typed {
        Some(t) => Ok(t.to_string()),
        None => engine.fresh_token(&trial).await,
    };
    let result = match token {
        Ok(token) => github::fetch_pull_requests(&trial.host, &token, false, "test").await,
        Err(e) => Err(e),
    };
    engine.broadcast(); // Updates the request counts in Settings.
    Ok(match result {
        Ok(r) => json!({ "ok": true, "viewer": r.viewer, "count": r.prs.len(), "rateLimit": r.rate_limit }),
        Err(e) => json!({ "ok": false, "error": e.message }),
    })
}

#[tauri::command]
pub fn poll_now(engine: Eng<'_>) {
    engine.poll_now();
}

/// Opens only https links on the configured GitHub host.
#[tauri::command]
pub async fn open_pr(app: AppHandle, engine: Eng<'_>, url: String, pr_id: Option<String>) -> Result<bool, String> {
    Ok((|| {
        use tauri_plugin_opener::OpenerExt;
        let host = engine.lock().settings.host.clone();
        let allowed = reqwest::Url::parse(&github::web_origin(&host)).ok().and_then(|u| u.host_str().map(str::to_string));
        let ok = reqwest::Url::parse(&url)
            .ok()
            .is_some_and(|u| u.scheme() == "https" && u.host_str().map(str::to_string) == allowed);
        if !ok {
            return false;
        }
        if app.opener().open_url(&url, None::<&str>).is_err() {
            return false;
        }
        if let Some(id) = pr_id.filter(|id| !id.is_empty()) {
            engine.mark_read(&id);
        }
        true
    })())
}

#[tauri::command]
pub async fn mark_read(engine: Eng<'_>, pr_id: String) -> Result<(), String> {
    engine.mark_read(&pr_id);
    Ok(())
}

#[tauri::command]
pub async fn snooze(engine: Eng<'_>, pr_id: String, mode: String) -> Result<(), String> {
    engine.set_snooze(&pr_id, &mode);
    Ok(())
}

#[tauri::command]
pub async fn clear_activity(engine: Eng<'_>) -> Result<(), String> {
    engine.clear_activity();
    Ok(())
}

#[tauri::command]
pub async fn re_request_review(engine: Eng<'_>, pr_id: String) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::ReRequest).await)
}

#[tauri::command]
pub async fn set_draft(engine: Eng<'_>, pr_id: String, draft: bool) -> Result<Value, String> {
    Ok(engine.change_pr(&pr_id, PrChange::Draft(draft)).await)
}

#[tauri::command]
pub async fn save_layout(engine: Eng<'_>, layout: Value) -> Result<Value, String> {
    let next = {
        let mut i = engine.lock();
        i.settings.analytics_layout = settings::sanitize_layout(&layout);
        i.settings.clone()
    };
    engine.save_settings_file(&next);
    engine.broadcast();
    Ok(serde_json::to_value(&next.analytics_layout).unwrap_or(Value::Null))
}

// Commands that aren't async run on the window's thread in Tauri, so the ones that touch the
// engine's state or files are async and run in the background instead.

// ---------- Analytics ----------
// Analytics are computed in the window, since they're needed only while it's open. Their
// GitHub requests come through here, so the token never reaches the window and every request
// is counted. Only reads are allowed.

async fn host_and_token(engine: &Engine) -> Result<(String, String), String> {
    let s = engine.lock().settings.clone();
    let token = engine.token(&s).await.map_err(|e| e.message)?;
    Ok((github::normalize_host(&s.host), token))
}

#[tauri::command]
pub async fn github_graphql(engine: Eng<'_>, query: String, variables: Value, purpose: Option<String>) -> Result<Value, String> {
    if query.to_lowercase().contains("mutation") {
        return Err("The window can only read from GitHub.".into());
    }
    // Settings > Usage counts the Branches view apart from analytics.
    let purpose = if purpose.as_deref() == Some("branches") { "branches" } else { "analytics" };
    let (host, token) = host_and_token(&engine).await?;
    github::graphql(&host, &token, &query, variables, purpose, false).await.map_err(|e| e.message)
}

#[tauri::command]
pub async fn github_rest(engine: Eng<'_>, path: String, accept: Option<String>) -> Result<Value, String> {
    if !path.starts_with('/') {
        return Err("Invalid path.".into());
    }
    let (host, token) = host_and_token(&engine).await?;
    let accept = accept.unwrap_or_else(|| "application/vnd.github+json".into());
    let (status, body) = github::rest(&host, &token, &path, "analytics", &accept).await.map_err(|e| e.message)?;
    Ok(json!({ "status": status, "body": body }))
}

#[tauri::command]
pub async fn analytics_cache_load(engine: Eng<'_>) -> Result<Value, String> {
    let v: Value = store::read_json(&engine.dir, "analytics-cache.json");
    Ok(if v.is_object() { v } else { json!({}) })
}

#[tauri::command]
pub async fn analytics_cache_save(engine: Eng<'_>, cache: Value) -> Result<(), String> {
    store::write_json(&engine.dir, "analytics-cache.json", &cache);
    engine.broadcast(); // Updates the request counts in Settings.
    Ok(())
}

/// Saves the CSV the window built. You pick the location in the system save dialog.
#[tauri::command]
pub async fn export_csv(app: AppHandle, csv: String, name: String) -> Result<Option<String>, String> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
    let mut dialog = app.dialog().file().set_title("Export analytics").set_file_name(&safe).add_filter("CSV", &["csv"]);
    if let Ok(dir) = app.path().download_dir() {
        dialog = dialog.set_directory(dir);
    }
    let Some(path) = dialog.blocking_save_file() else { return Ok(None) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    // A byte order mark lets Excel read the file as UTF-8.
    std::fs::write(&path, format!("\u{FEFF}{csv}")).map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

// ---------- Branches ----------

/// Deletes branches on GitHub. Each must still point at the commit the window saw.
#[tauri::command]
pub async fn prune_branches(engine: Eng<'_>, items: Vec<branches::BranchRef>) -> Result<Value, String> {
    branches::check_items(&items)?;
    let (host, token) = host_and_token(&engine).await?;
    let results = branches::prune(&host, &token, &items).await;
    let done: Vec<branches::BranchRef> = items.iter().filter(|b| results.iter().any(|r| r.ok && r.repo == b.repo && r.name == b.name)).cloned().collect();
    branches::remember(&engine.dir, &host, &done, &[]);
    // Pruning a branch closes its open pull request, so the PR list checks again.
    if !done.is_empty() {
        engine.poll_now();
    }
    engine.broadcast(); // Updates the request counts in Settings.
    Ok(json!({ "results": results, "pruned": branches::recent(&engine.dir, &host) }))
}

/// Creates pruned branches again at their last commit.
#[tauri::command]
pub async fn restore_branches(engine: Eng<'_>, items: Vec<branches::BranchRef>) -> Result<Value, String> {
    branches::check_items(&items)?;
    let (host, token) = host_and_token(&engine).await?;
    let results = branches::restore(&host, &token, &items).await;
    let done: Vec<branches::BranchRef> = items.iter().filter(|b| results.iter().any(|r| r.ok && r.repo == b.repo && r.name == b.name)).cloned().collect();
    branches::remember(&engine.dir, &host, &[], &done);
    engine.broadcast();
    Ok(json!({ "results": results, "pruned": branches::recent(&engine.dir, &host) }))
}

/// Branches pruned in the last 30 days, newest first.
#[tauri::command]
pub async fn pruned_branches(engine: Eng<'_>) -> Result<Value, String> {
    let host = engine.lock().settings.host.clone();
    Ok(json!(branches::recent(&engine.dir, &host)))
}

/// Forgets a pruned branch without restoring it.
#[tauri::command]
pub async fn forget_pruned(engine: Eng<'_>, items: Vec<branches::BranchRef>) -> Result<Value, String> {
    let host = engine.lock().settings.host.clone();
    branches::remember(&engine.dir, &host, &[], &items);
    Ok(json!(branches::recent(&engine.dir, &host)))
}
