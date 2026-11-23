//! Mergewatch's own notification pop-ups: cards that slide in at the bottom-right corner of the
//! screen, stay for a few seconds, and leave. Like the main window, the pop-up window exists only
//! while it shows a card, so it costs nothing the rest of the time.

use crate::window;
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const POPUP: &str = "popup";
/// The window's width in logical pixels: a 360-pixel card plus room for its shadow.
const WIDTH: f64 = 392.0;
const MAX_HEIGHT: f64 = 640.0;
/// At most this many cards at once. A new card replaces the oldest.
const MAX_CARDS: usize = 4;

/// One card. kind is the event type, such as "review_requested", or "summary" for a group.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: u64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub pr_id: Option<String>,
    /// Opens on GitHub from the card's button.
    pub url: Option<String>,
    /// On a PR you can merge: the button's text, such as "Squash and merge".
    pub merge_label: Option<String>,
    /// The start of the comment the card is about.
    pub quote: Option<String>,
}

#[derive(Default)]
pub struct Popups {
    cards: Mutex<Vec<Card>>,
    next: AtomicU64,
}

impl Popups {
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Card>> {
        self.cards.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Shows a card, opening the pop-up window when it isn't open.
    pub fn push(&self, app: &AppHandle, mut card: Card) {
        card.id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let dropped: Vec<u64> = {
            let mut cards = self.lock();
            cards.push(card.clone());
            let extra = cards.len().saturating_sub(MAX_CARDS);
            cards.drain(..extra).map(|c| c.id).collect()
        };
        match app.get_webview_window(POPUP) {
            Some(_) => {
                for id in dropped {
                    let _ = app.emit_to(POPUP, "popup:remove", id);
                }
                let _ = app.emit_to(POPUP, "popup:add", card);
            }
            None => open(app),
        }
    }

    /// The cards to show, for a pop-up window that just loaded.
    pub fn current(&self) -> Vec<Card> {
        self.lock().clone()
    }

    /// Forgets a card that left. Closes the window after the last one.
    pub fn dismiss(&self, app: &AppHandle, id: u64) {
        let empty = {
            let mut cards = self.lock();
            cards.retain(|c| c.id != id);
            cards.is_empty()
        };
        if empty {
            if let Some(w) = app.get_webview_window(POPUP) {
                let _ = w.close();
            }
        }
    }

    /// Takes away a PR's cards, after you've seen the PR somewhere else.
    pub fn remove_pr(&self, app: &AppHandle, pr_id: &str) {
        let gone: Vec<u64> = self.lock().iter().filter(|c| c.pr_id.as_deref() == Some(pr_id)).map(|c| c.id).collect();
        for id in gone {
            let _ = app.emit_to(POPUP, "popup:remove", id);
        }
    }

    pub fn clear(&self, app: &AppHandle) {
        self.lock().clear();
        if let Some(w) = app.get_webview_window(POPUP) {
            let _ = w.close();
        }
    }
}

/// Opens the pop-up window, hidden until its cards are drawn and it's sized to fit them.
fn open(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if app.get_webview_window(POPUP).is_some() {
            return;
        }
        let builder = WebviewWindowBuilder::new(&app, POPUP, WebviewUrl::App("popup.html".into()))
            .title("Mergewatch notification")
            .inner_size(WIDTH, 120.0)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            // Never takes the keyboard from the app you're using.
            .focused(false)
            .focusable(false)
            // The same browser flags as the main window: windows sharing a browser data folder
            // must use the same ones.
            .additional_browser_args(window::WEBVIEW2_ARGS)
            .visible(false);
        if let Err(e) = builder.build() {
            eprintln!("Could not open the notification pop-up: {e}");
        }
    });
}

/// Sizes the window to its cards and puts it in the bottom-right corner of the primary screen,
/// above the taskbar. Shows it the first time.
pub fn place(app: &AppHandle, height: f64) {
    let Some(w) = app.get_webview_window(POPUP) else { return };
    let monitor = app.primary_monitor().ok().flatten().or_else(|| w.current_monitor().ok().flatten());
    if let Some(m) = monitor {
        let scale = m.scale_factor();
        let area = m.work_area();
        let width = (WIDTH * scale).round() as u32;
        let height = (height.clamp(1.0, MAX_HEIGHT) * scale).round() as u32;
        let x = area.position.x + area.size.width as i32 - width as i32;
        let y = area.position.y + area.size.height as i32 - height as i32;
        let _ = w.set_position(PhysicalPosition::new(x, y));
        let _ = w.set_size(PhysicalSize::new(width, height));
    }
    if !w.is_visible().unwrap_or(true) {
        let _ = w.show();
    }
}

/// The text for a merge button, such as "Squash and merge".
pub fn merge_label(method: &str) -> &'static str {
    match method {
        "SQUASH" => "Squash and merge",
        "REBASE" => "Rebase and merge",
        _ => "Merge",
    }
}

/// Whether the system wants notifications now. Off during presentations, full-screen apps and
/// games, and while the screen is locked. The system's own notifications respect these
/// already, so a pop-up then becomes one of those instead.
pub fn system_allows_popups() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS};
        // SAFETY: a plain query with no arguments.
        return unsafe { SHQueryUserNotificationState() }.map(|s| s == QUNS_ACCEPTS_NOTIFICATIONS).unwrap_or(true);
    }
    #[allow(unreachable_code)]
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_labels() {
        assert_eq!(merge_label("SQUASH"), "Squash and merge");
        assert_eq!(merge_label("REBASE"), "Rebase and merge");
        assert_eq!(merge_label("MERGE"), "Merge");
    }
}
