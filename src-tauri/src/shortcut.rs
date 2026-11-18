//! The global shortcut that opens the quick switcher from any app.

use crate::settings::Settings;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

/// Checks that a shortcut such as "Ctrl+Shift+Alt+M" can be registered: it needs at least one
/// modifier, so typing never triggers it.
pub fn parse(text: &str) -> Result<Shortcut, String> {
    let lower = text.to_lowercase();
    let has_modifier = ["ctrl", "control", "alt", "shift", "super", "cmd", "commandorcontrol"]
        .iter()
        .any(|m| lower.split('+').any(|part| part == *m));
    if !has_modifier {
        return Err("A shortcut needs Ctrl, Alt, or Shift, plus a key.".into());
    }
    text.parse::<Shortcut>().map_err(|_| format!("\"{text}\" isn't a shortcut Mergewatch can use."))
}

/// Registers the switcher shortcut, or removes it when the feature is off. Returns an error
/// when the shortcut is invalid or another app already uses it.
pub fn apply(app: &AppHandle, s: &Settings) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if !s.features.quick_switcher {
        return Ok(());
    }
    let shortcut = parse(&s.switcher_shortcut)?;
    gs.register(shortcut).map_err(|_| format!("{} is in use by another app. Pick a different shortcut.", s.switcher_shortcut))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_need_a_modifier() {
        assert!(parse("Ctrl+Shift+Alt+M").is_ok());
        assert!(parse("Alt+Shift+K").is_ok());
        assert!(parse("M").is_err());
        assert!(parse("Ctrl+NotAKey").is_err());
    }
}
