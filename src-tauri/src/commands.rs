//! Commands the window calls, through the window.api object that src/bridge.js provides.

use crate::engine::{Engine, PrChange};
use crate::settings::{self, Settings};
use crate::{feed, github, shortcut, store};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{AppHandle, State};

type Eng<'a> = State<'a, Arc<Engine>>;

#[tauri::command]
pub fn get_state(engine: Eng<'_>) -> Value {
    engine.snapshot_for_window()
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, engine: Eng<'_>, input: Value) -> Result<Value, String> {
    let current = engine.lock().settings.clone();
    let (next, token) = settings::apply_form(&current, &input);
    if let Some(token) = token {
        settings::write_token(&token)?;
    }
    let has_token = settings::read_token().is_some();
    apply_start_at_login(&app, next.start_at_login);
    let mut next = next;
    // An unusable shortcut keeps the one that worked, and Settings says why.
    let shortcut_error = shortcut::apply(&app, &next).err();
    if shortcut_error.is_some() && next.switcher_shortcut != current.switcher_shortcut {
        next.switcher_shortcut = current.switcher_shortcut.clone();
        let _ = shortcut::apply(&app, &next);
    }
    if !next.features.rainmeter {
        feed::remove(&engine.dir);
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
        i.settings = next.clone();
        i.has_token = has_token;
        if host_changed {
            i.data = Default::default();
        }
    }
    engine.save_settings_file(&next);
    engine.update_tray(); // Writes the Rainmeter feed right away when it was just turned on.
    engine.poll_now();
    let mut view = settings::public_view(&next, has_token);
    view["shortcutError"] = json!(shortcut_error);
    Ok(view)
}

/// Whether Rainmeter is installed and has a skins folder, and whether the skin is installed.
/// Settings asks each time it opens, so Rainmeter installed later shows up there.
#[tauri::command]
pub fn rainmeter_status(app: AppHandle) -> Value {
    use tauri::Manager;
    let skins = feed::skins_dir(app.path().document_dir().ok());
    feed::rainmeter_state(feed::rainmeter_exe().is_some(), skins.as_deref())
}

#[tauri::command]
pub fn open_rainmeter_site(app: AppHandle) -> bool {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(feed::RAINMETER_SITE, None::<&str>).is_ok()
}

/// Installs the Rainmeter skin and asks Rainmeter to load it. Keeps the user's skin unless
/// `restore` is set, in which case their copy is saved as Mergewatch.ini.bak first.
#[tauri::command]
pub async fn install_rainmeter_skin(app: AppHandle, engine: Eng<'_>, restore: Option<bool>) -> Result<Value, String> {
    use tauri::Manager;
    let Some(skins) = feed::skins_dir(app.path().document_dir().ok()) else {
        return Ok(json!({ "ok": false, "error": "Rainmeter's skins folder wasn't found. Install Rainmeter and start it one time, then try again." }));
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let file = feed::install(&skins, &feed::status_path(&engine.dir), &exe, restore.unwrap_or(false))
        .map_err(|e| format!("Could not write the skin: {e}"))?;
    let path = skins.join("Mergewatch").join("Mergewatch.ini");
    engine.update_tray();
    // Rainmeter finds new skins after a refresh, then loads this one.
    let loaded = match feed::rainmeter_exe() {
        Some(rm) => tauri::async_runtime::spawn_blocking(move || {
            let run = |args: &[&str]| std::process::Command::new(&rm).args(args).status().is_ok_and(|s| s.success());
            let refreshed = run(&["!RefreshApp"]);
            std::thread::sleep(std::time::Duration::from_secs(2));
            refreshed && run(&["!ActivateConfig", "Mergewatch", "Mergewatch.ini"])
        })
        .await
        .unwrap_or(false),
        None => false,
    };
    let file = match file {
        feed::SkinFile::Created => "created",
        feed::SkinFile::Kept => "kept",
        feed::SkinFile::Replaced => "replaced",
    };
    Ok(json!({ "ok": true, "path": path.to_string_lossy(), "loaded": loaded, "file": file }))
}

#[tauri::command]
pub fn mute_repo(engine: Eng<'_>, repo: String, muted: bool) {
    engine.mute_repo(&repo, muted);
}

#[tauri::command]
pub fn save_views(engine: Eng<'_>, views: Value) -> Value {
    engine.save_views(&views)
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
        None => engine.token(&trial).await,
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
pub fn open_pr(app: AppHandle, engine: Eng<'_>, url: String, pr_id: Option<String>) -> bool {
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
}

#[tauri::command]
pub fn mark_read(engine: Eng<'_>, pr_id: String) {
    engine.mark_read(&pr_id);
}

#[tauri::command]
pub fn snooze(engine: Eng<'_>, pr_id: String, mode: String) {
    engine.set_snooze(&pr_id, &mode);
}

#[tauri::command]
pub fn clear_activity(engine: Eng<'_>) {
    engine.clear_activity();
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
pub fn save_layout(engine: Eng<'_>, layout: Value) -> Value {
    let next = {
        let mut i = engine.lock();
        i.settings.analytics_layout = settings::sanitize_layout(&layout);
        i.settings.clone()
    };
    engine.save_settings_file(&next);
    engine.broadcast();
    serde_json::to_value(&next.analytics_layout).unwrap_or(Value::Null)
}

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
pub async fn github_graphql(engine: Eng<'_>, query: String, variables: Value) -> Result<Value, String> {
    if query.to_lowercase().contains("mutation") {
        return Err("Analytics can only read from GitHub.".into());
    }
    let (host, token) = host_and_token(&engine).await?;
    github::graphql(&host, &token, &query, variables, "analytics", false).await.map_err(|e| e.message)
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
pub fn analytics_cache_load(engine: Eng<'_>) -> Value {
    let v: Value = store::read_json(&engine.dir, "analytics-cache.json");
    if v.is_object() { v } else { json!({}) }
}

#[tauri::command]
pub fn analytics_cache_save(engine: Eng<'_>, cache: Value) {
    store::write_json(&engine.dir, "analytics-cache.json", &cache);
    engine.broadcast(); // Updates the request counts in Settings.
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
