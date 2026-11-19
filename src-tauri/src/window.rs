//! The window exists only while it's open. Closing it frees the web view's memory, and the
//! tray icon creates it again. Polling and notifications run without it.

use crate::engine::Engine;
use std::sync::Arc;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, Theme, WebviewUrl, WebviewWindowBuilder};

pub const MAIN: &str = "main";

pub const WEBVIEW2_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-component-update";

/// The title bar theme for a theme setting. None follows the system.
pub fn native_theme(theme: &str) -> Option<Theme> {
    match theme {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    }
}

/// Brings the window to the front. Windows lets an app take the focus only right after you used
/// it, and selecting a pop-up card doesn't count, so the window is raised above the others
/// first: then it's in front even when the system keeps the focus where it was.
fn bring_to_front(w: &tauri::WebviewWindow) {
    let _ = w.show();
    let _ = w.set_always_on_top(true);
    let _ = w.set_always_on_top(false);
    let _ = w.set_focus();
}

pub fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        bring_to_front(&w);
        return;
    }
    // Creating a window waits on the main thread, so it happens off the caller's thread.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if app.get_webview_window(MAIN).is_some() {
            return;
        }
        let theme = app.try_state::<Arc<Engine>>().map(|e| e.lock().settings.theme.clone()).unwrap_or_default();
        let built = WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::App("index.html".into()))
            .title("Mergewatch")
            .theme(native_theme(&theme))
            .inner_size(1100.0, 760.0)
            .min_inner_size(560.0, 400.0)
            // Tauri's default WebView2 flags, plus no component updates. Without it, WebView2
            // downloads Edge components the app never uses, such as a video DRM module, ad-filter
            // lists, and speech recognition: about 57 MB. Other platforms ignore these flags.
            .additional_browser_args(WEBVIEW2_ARGS)
            // Hidden until drawn, so there's no blank frame first.
            .visible(false)
            .on_page_load(|w, payload| {
                if payload.event() == PageLoadEvent::Finished {
                    bring_to_front(&w);
                    if let Some(engine) = w.try_state::<Arc<Engine>>() {
                        engine.on_window_ready();
                    }
                    // MW_CLICK="clear-activity" clicks the element with that ID 15 seconds after
                    // the window loads, for testing.
                    if let Ok(id) = std::env::var("MW_CLICK") {
                        let w = w.clone();
                        tauri::async_runtime::spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
                            let id = serde_json::to_string(&id).unwrap_or_default();
                            let _ = w.eval(format!("document.getElementById({id})?.click()"));
                        });
                    }
                }
            })
            .build();
        if let Err(e) = built {
            eprintln!("Could not open the window: {e}");
        }
    });
}
