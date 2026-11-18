//! The tray icon and its menu, plus the badges that show PRs with new activity: a dot on the
//! tray icon, a number on the Windows taskbar button, and the dock or launcher count elsewhere.

use crate::engine::Engine;
use crate::window;
use std::sync::Arc;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

const TRAY: &[u8] = include_bytes!("../icons/tray.png");
const TRAY_UNREAD: &[u8] = include_bytes!("../icons/tray-unread.png");
const ID: &str = "main";

#[cfg(windows)]
fn badge(count: usize) -> &'static [u8] {
    match count {
        1 => include_bytes!("../icons/badges/badge-1.png"),
        2 => include_bytes!("../icons/badges/badge-2.png"),
        3 => include_bytes!("../icons/badges/badge-3.png"),
        4 => include_bytes!("../icons/badges/badge-4.png"),
        5 => include_bytes!("../icons/badges/badge-5.png"),
        6 => include_bytes!("../icons/badges/badge-6.png"),
        7 => include_bytes!("../icons/badges/badge-7.png"),
        8 => include_bytes!("../icons/badges/badge-8.png"),
        9 => include_bytes!("../icons/badges/badge-9.png"),
        _ => include_bytes!("../icons/badges/badge-9plus.png"),
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Mergewatch", true, None::<&str>)?;
    let refresh = MenuItem::with_id(app, "refresh", "Refresh now", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &refresh, &separator, &quit])?;
    TrayIconBuilder::with_id(ID)
        .icon(Image::from_bytes(TRAY)?)
        .tooltip("Mergewatch")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => window::show_window(app),
            "refresh" => {
                if let Some(engine) = app.try_state::<Arc<Engine>>() {
                    engine.poll_now();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                window::show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Shows how many PRs have new activity. Snoozed PRs don't count.
pub fn update(app: &AppHandle, count: usize) {
    if let Some(tray) = app.tray_by_id(ID) {
        if let Ok(img) = Image::from_bytes(if count > 0 { TRAY_UNREAD } else { TRAY }) {
            let _ = tray.set_icon(Some(img));
        }
        let tip = if count > 0 { format!("Mergewatch: {count} PR(s) with new activity") } else { "Mergewatch".into() };
        let _ = tray.set_tooltip(Some(tip));
    }
    if let Some(w) = app.get_webview_window(window::MAIN) {
        #[cfg(windows)]
        {
            let icon = if count > 0 { Image::from_bytes(badge(count)).ok() } else { None };
            let _ = w.set_overlay_icon(icon);
        }
        #[cfg(not(windows))]
        {
            let _ = w.set_badge_count(if count > 0 { Some(count as i64) } else { None });
        }
    }
}
