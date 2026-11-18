//! Desktop notifications. On Windows they go through WinRT, so a click opens the PR in the app
//! and notifications can be removed from the notification center by PR. On macOS and Linux
//! they go through Tauri's notification plugin.

use tauri::AppHandle;

/// The Windows app ID. Installed builds use the ID the installer gives the Start menu shortcut.
/// Development builds have no shortcut, so they borrow PowerShell's ID, which Windows always
/// shows; their notifications are labeled Windows PowerShell.
#[cfg(windows)]
pub fn app_user_model_id() -> &'static str {
    if cfg!(debug_assertions) {
        "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe"
    } else {
        "dev.mergewatch.tauri"
    }
}

/// Gives the process the installed app's ID, so its taskbar button and notifications group
/// with the Start menu shortcut.
pub fn register_app_id() {
    #[cfg(windows)]
    if !cfg!(debug_assertions) {
        let id = windows::core::HSTRING::from(app_user_model_id());
        // SAFETY: called once at startup with a valid, NUL-terminated string.
        let _ = unsafe { windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&id) };
    }
}

#[cfg(windows)]
mod win {
    use super::app_user_model_id;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use windows::core::{Result, HSTRING};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

    pub const GROUP: &str = "mergewatch";

    /// A short tag for a PR, so its notifications can be found again, even after a restart.
    pub fn tag_for(pr_id: Option<&str>) -> String {
        let mut h = DefaultHasher::new();
        pr_id.unwrap_or("several").hash(&mut h);
        format!("{:016x}", h.finish())
    }

    fn escape(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
    }

    pub fn show(title: &str, body: &str, tag: &str, on_click: impl Fn() + Send + 'static) -> Result<ToastNotification> {
        let xml = XmlDocument::new()?;
        xml.LoadXml(&HSTRING::from(format!(
            "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
            escape(title),
            escape(body)
        )))?;
        let toast = ToastNotification::CreateToastNotification(&xml)?;
        toast.SetTag(&HSTRING::from(tag))?;
        toast.SetGroup(&HSTRING::from(GROUP))?;
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            on_click();
            Ok(())
        }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_user_model_id()))?.Show(&toast)?;
        Ok(toast)
    }

    pub fn remove(tag: &str) -> Result<()> {
        ToastNotificationManager::History()?.RemoveGroupedTagWithId(&HSTRING::from(tag), &HSTRING::from(GROUP), &HSTRING::from(app_user_model_id()))
    }

    pub fn clear() -> Result<()> {
        ToastNotificationManager::History()?.ClearWithId(&HSTRING::from(app_user_model_id()))
    }
}

/// Keeps recent notifications alive: Windows reports a click only while its object exists.
#[derive(Default)]
pub struct Notifier {
    #[cfg(windows)]
    kept: std::sync::Mutex<Vec<windows::UI::Notifications::ToastNotification>>,
}

#[cfg(windows)]
const MAX_KEPT: usize = 50;

impl Notifier {
    /// Shows a notification. A click opens the app and, for one PR, selects it.
    pub fn show(&self, app: &AppHandle, title: &str, body: &str, pr_id: Option<String>) {
        #[cfg(windows)]
        {
            let tag = win::tag_for(pr_id.as_deref());
            let handle = app.clone();
            let on_click = move || {
                let handle = handle.clone();
                let pr_id = pr_id.clone();
                tauri::async_runtime::spawn(async move {
                    use tauri::Manager;
                    if let Some(engine) = handle.try_state::<std::sync::Arc<crate::engine::Engine>>() {
                        engine.open_from_notification(pr_id);
                    }
                });
            };
            match win::show(title, body, &tag, on_click) {
                Ok(toast) => {
                    if let Ok(mut kept) = self.kept.lock() {
                        kept.push(toast);
                        let extra = kept.len().saturating_sub(MAX_KEPT);
                        kept.drain(..extra);
                    }
                }
                Err(e) => eprintln!("Could not show a notification: {e}"),
            }
        }
        #[cfg(not(windows))]
        {
            use tauri_plugin_notification::NotificationExt;
            let _ = pr_id;
            if let Err(e) = app.notification().builder().title(title).body(body).show() {
                eprintln!("Could not show a notification: {e}");
            }
        }
    }

    /// Removes a PR's notifications from the notification center, including earlier runs' ones.
    pub fn dismiss(&self, pr_id: &str) {
        #[cfg(windows)]
        let _ = win::remove(&win::tag_for(Some(pr_id)));
        #[cfg(not(windows))]
        let _ = pr_id;
    }

    /// Removes all of the app's notifications from the notification center.
    pub fn clear_all(&self) {
        #[cfg(windows)]
        {
            let _ = win::clear();
            if let Ok(mut kept) = self.kept.lock() {
                kept.clear();
            }
        }
    }
}
