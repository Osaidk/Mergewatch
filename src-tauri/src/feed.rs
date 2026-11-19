//! The Rainmeter feed: a small text file with counts from the last check, and a Rainmeter skin
//! that shows it. The feed costs no GitHub requests; it reuses what the last check found.
//!
//! The default skin ships as `rainmeter/Mergewatch/Mergewatch.ini`. After it's installed, the
//! skin belongs to the user: Mergewatch writes it only when it's missing or when the user asks to
//! restore it. What depends on this computer (the feed's path, the app's path, and the
//! background) goes in `@Resources\Mergewatch.inc`, which Mergewatch keeps up to date.

use crate::model::Pr;
use crate::time::ms;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const HOUR_MS: i64 = 60 * 60 * 1000;

/// The default skin, built into the app.
pub const DEFAULT_SKIN: &str = include_str!("../../rainmeter/Mergewatch/Mergewatch.ini");
/// Where to get Rainmeter, for Settings when it isn't installed.
pub const RAINMETER_SITE: &str = "https://www.rainmeter.net/";
/// The line that marks a skin made for the include file. Skins from before it get replaced.
const INCLUDE_LINE: &str = "#@#mergewatch.inc";

pub fn status_path(dir: &Path) -> PathBuf {
    dir.join("rainmeter").join("status.txt")
}

fn wait_text(since_ms: i64) -> String {
    if since_ms >= DAY_MS { format!("{}d", since_ms / DAY_MS) } else { format!("{}h", (since_ms / HOUR_MS).max(1)) }
}

/// The feed's text, one value per line in a fixed order that the skin reads.
pub fn status_text(prs: &[Pr], unread: &BTreeMap<String, i64>, people: &BTreeMap<String, String>, updated: &str, now: i64) -> String {
    let mine = || prs.iter().filter(|p| p.relation == "author");
    let count = |f: &dyn Fn(&Pr) -> bool| prs.iter().filter(|p| f(p)).count();
    let your_turn = count(&|p| p.your_turn);
    let failing = count(&|p| matches!(p.ci_state.as_deref(), Some("FAILURE" | "ERROR")));
    let ready = count(&|p| p.ready_to_merge);
    let waiting: Vec<&Pr> = mine().filter(|p| p.blocked.as_ref().is_some_and(|b| b.kind == "reviewers")).collect();
    let unread_count = unread.keys().filter(|id| prs.iter().any(|p| &p.id == *id)).count();
    // Your PR that has waited longest for a review, from when its reviewers were asked.
    let oldest = waiting
        .iter()
        .map(|p| {
            let asked = p.requested_at.values().map(|t| ms(t)).min().unwrap_or_else(|| ms(&p.created_at));
            (asked, p)
        })
        .min_by_key(|(asked, _)| *asked)
        .map(|(asked, p)| {
            let who = p.blocked.as_ref().and_then(|b| b.who.first()).map(|l| people.get(l).cloned().unwrap_or_else(|| l.clone()));
            let repo = p.repo.rsplit('/').next().unwrap_or(&p.repo);
            match who {
                Some(who) => format!("{repo} #{} · {who} · {}", p.number, wait_text(now - asked)),
                None => format!("{repo} #{} · {}", p.number, wait_text(now - asked)),
            }
        })
        .unwrap_or_else(|| "None".into());
    format!(
        "[Mergewatch]\nOpen={}\nYourTurn={your_turn}\nFailing={failing}\nReady={ready}\nWaiting={}\nUnread={unread_count}\nOldest={oldest}\nUpdated={updated}\nEnd=1\n",
        prs.len(),
        waiting.len()
    )
}

/// Writes the feed when its text changed.
pub fn write(dir: &Path, text: &str) -> std::io::Result<()> {
    let path = status_path(dir);
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    std::fs::create_dir_all(path.parent().unwrap_or(dir))?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

/// Removes the feed, for when it's turned off.
pub fn remove(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir.join("rainmeter"));
}

/// Reads a Rainmeter file, which is UTF-16 when it starts with a byte order mark.
fn read_ini(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&units))
    } else {
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// Rainmeter's skins folder, from its settings or the default under Documents.
pub fn skins_dir(documents: Option<PathBuf>) -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let from_ini = appdata
        .and_then(|a| read_ini(&a.join("Rainmeter").join("Rainmeter.ini")))
        .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("SkinPath=").map(|p| PathBuf::from(p.trim()))))
        .filter(|p| p.is_dir());
    from_ini.or_else(|| documents.map(|d| d.join("Rainmeter").join("Skins")).filter(|p| p.is_dir()))
}

pub fn rainmeter_exe() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|v| std::env::var_os(v))
        .map(|p| PathBuf::from(p).join("Rainmeter").join("Rainmeter.exe"))
        .find(|p| p.is_file())
}

fn skin_path(skins: &Path) -> PathBuf {
    skins.join("Mergewatch").join("Mergewatch.ini")
}

fn include_path(skins: &Path) -> PathBuf {
    skins.join("Mergewatch").join("@Resources").join("Mergewatch.inc")
}

/// Whether a skin reads the include file. Skins written before the include file don't.
fn uses_include(skin: &str) -> bool {
    skin.to_lowercase().contains(INCLUDE_LINE)
}

/// What Settings shows: "ready" when Rainmeter's skins folder exists, "notStarted" when
/// Rainmeter is installed but hasn't made that folder yet, and "missing" otherwise.
pub fn rainmeter_state(exe_found: bool, skins: Option<&Path>) -> Value {
    let state = match (skins, exe_found) {
        (Some(_), _) => "ready",
        (None, true) => "notStarted",
        (None, false) => "missing",
    };
    let skin = skins.and_then(|s| read_ini(&skin_path(s)));
    json!({
        "state": state,
        "skinInstalled": skin.is_some(),
        "skinOutdated": skin.as_deref().is_some_and(|t| !uses_include(t)),
    })
}

/// The include file: the values that depend on this computer. Uses illustro's background when
/// that skin is installed, and a plain dark background otherwise.
pub fn include_text(status: &Path, exe: &Path, illustro_background: bool) -> String {
    let (image, mode) = if illustro_background { ("#SKINSPATH#illustro\\@Resources\\Background.png", 3) } else { ("", 2) };
    format!(
        "; Written by Mergewatch, which keeps this file up to date. To change a value, set it in\n\
         ; Mergewatch.ini after the @Include line instead.\n\n\
         [Variables]\n\
         statusFile={status}\n\
         mergewatchExe={exe}\n\
         backgroundImage={image}\n\
         backgroundMode={mode}\n\
         backgroundColor=0,0,0,150\n",
        status = status.display(),
        exe = exe.display(),
    )
}

/// Writes text as UTF-16 with a byte order mark and Windows line endings, which Rainmeter reads
/// as Unicode and text editors keep when they save. Skips the write when nothing changed.
fn write_utf16(path: &Path, text: &str) -> std::io::Result<()> {
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    if std::fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, bytes)
}

/// What happened to the skin file during an install.
#[derive(Debug, PartialEq)]
pub enum SkinFile {
    /// There was no skin, so the default was written.
    Created,
    /// The user's skin was left as it was.
    Kept,
    /// The old skin was saved as Mergewatch.ini.bak, then the default was written.
    Replaced,
}

/// Installs the skin. The include file is always brought up to date. The skin itself is written
/// only when it's missing, when `restore` is set, or when it's from before the include file.
pub fn install(skins: &Path, status: &Path, exe: &Path, restore: bool) -> std::io::Result<SkinFile> {
    let illustro = skins.join("illustro").join("@Resources").join("Background.png").is_file();
    write_utf16(&include_path(skins), &include_text(status, exe, illustro))?;
    let path = skin_path(skins);
    let result = match read_ini(&path) {
        None => SkinFile::Created,
        Some(old) if restore || !uses_include(&old) => {
            std::fs::copy(&path, path.with_extension("ini.bak"))?;
            SkinFile::Replaced
        }
        Some(_) => return Ok(SkinFile::Kept),
    };
    write_utf16(&path, DEFAULT_SKIN)?;
    Ok(result)
}

/// Brings the include file up to date when the skin is installed, for example after Mergewatch
/// moves. Never touches the skin itself.
pub fn sync_include(skins: &Path, status: &Path, exe: &Path) -> std::io::Result<()> {
    if !skin_path(skins).is_file() {
        return Ok(());
    }
    let illustro = skins.join("illustro").join("@Resources").join("Background.png").is_file();
    write_utf16(&include_path(skins), &include_text(status, exe, illustro))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Blocked;

    #[test]
    fn status_lists_counts_in_order() {
        let now = ms("2026-11-18T12:00:00Z");
        let waiting = Pr {
            id: "a".into(),
            relation: "author".into(),
            repo: "o/core".into(),
            number: 7,
            created_at: "2026-11-10T00:00:00Z".into(),
            requested_at: BTreeMap::from([("rh".into(), "2026-11-16T12:00:00Z".into())]),
            blocked: Some(Blocked { kind: "reviewers".into(), who: vec!["rh".into()], reason: String::new() }),
            ..Default::default()
        };
        let turn = Pr { id: "b".into(), relation: "review-requested".into(), your_turn: true, ci_state: Some("FAILURE".into()), ..Default::default() };
        let people = BTreeMap::from([("rh".to_string(), "Reed".to_string())]);
        let text = status_text(&[waiting, turn], &BTreeMap::from([("b".into(), 2), ("gone".into(), 1)]), &people, "12:00", now);
        assert_eq!(text, "[Mergewatch]\nOpen=2\nYourTurn=1\nFailing=1\nReady=0\nWaiting=1\nUnread=1\nOldest=core #7 · Reed · 2d\nUpdated=12:00\nEnd=1\n");
    }

    #[test]
    fn default_skin_reads_the_include_file() {
        assert!(uses_include(DEFAULT_SKIN));
        for var in ["#statusFile#", "#mergewatchExe#", "#backgroundImage#", "#backgroundMode#", "#backgroundColor#"] {
            assert!(DEFAULT_SKIN.contains(var), "{var}");
        }
        assert!(DEFAULT_SKIN.contains("[measureReady]") && DEFAULT_SKIN.contains("StringIndex=4"));
    }

    #[test]
    fn include_points_at_the_feed_and_picks_a_background() {
        let inc = include_text(Path::new("C:\\data\\rainmeter\\status.txt"), Path::new("C:\\Program Files\\Mergewatch\\mergewatch.exe"), true);
        assert!(inc.contains("statusFile=C:\\data\\rainmeter\\status.txt"));
        assert!(inc.contains("mergewatchExe=C:\\Program Files\\Mergewatch\\mergewatch.exe"));
        assert!(inc.contains("backgroundImage=#SKINSPATH#illustro\\@Resources\\Background.png") && inc.contains("backgroundMode=3"));
        let plain = include_text(Path::new("s"), Path::new("e"), false);
        assert!(plain.contains("backgroundImage=\n") && plain.contains("backgroundMode=2"));
    }

    #[test]
    fn state_follows_what_is_installed() {
        let dir = std::env::temp_dir().join(format!("mw-feed-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(rainmeter_state(false, None)["state"], "missing");
        assert_eq!(rainmeter_state(true, None)["state"], "notStarted");
        let ready = rainmeter_state(false, Some(&dir));
        assert_eq!((ready["state"].as_str(), ready["skinInstalled"].as_bool()), (Some("ready"), Some(false)));
        std::fs::create_dir_all(dir.join("Mergewatch")).unwrap();
        std::fs::write(skin_path(&dir), "[Rainmeter]\n").unwrap();
        assert_eq!(rainmeter_state(false, Some(&dir))["skinOutdated"], true);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn install_keeps_the_users_skin() {
        let dir = std::env::temp_dir().join(format!("mw-feed-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (status, exe) = (Path::new("C:\\s.txt"), Path::new("C:\\m.exe"));

        assert_eq!(install(&dir, status, exe, false).unwrap(), SkinFile::Created);
        let skin = read_ini(&skin_path(&dir)).unwrap();
        assert!(skin.contains("\r\n") && !skin.contains("\r\r"));
        assert!(read_ini(&include_path(&dir)).unwrap().contains("statusFile=C:\\s.txt"));

        // The user's change survives another install, and the include file follows a new path.
        write_utf16(&skin_path(&dir), &DEFAULT_SKIN.replace("textSize=8", "textSize=11")).unwrap();
        assert_eq!(install(&dir, Path::new("C:\\new.txt"), exe, false).unwrap(), SkinFile::Kept);
        assert!(read_ini(&skin_path(&dir)).unwrap().contains("textSize=11"));
        assert!(read_ini(&include_path(&dir)).unwrap().contains("statusFile=C:\\new.txt"));

        // Restoring saves the user's copy first.
        assert_eq!(install(&dir, status, exe, true).unwrap(), SkinFile::Replaced);
        assert!(read_ini(&skin_path(&dir)).unwrap().contains("textSize=8"));
        assert!(read_ini(&skin_path(&dir).with_extension("ini.bak")).unwrap().contains("textSize=11"));

        // A skin from before the include file gets replaced, with a backup.
        write_utf16(&skin_path(&dir), "[Rainmeter]\nstatusFile=old\n").unwrap();
        assert_eq!(install(&dir, status, exe, false).unwrap(), SkinFile::Replaced);
        assert!(uses_include(&read_ini(&skin_path(&dir)).unwrap()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sync_include_waits_for_the_skin() {
        let dir = std::env::temp_dir().join(format!("mw-feed-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        sync_include(&dir, Path::new("s"), Path::new("e")).unwrap();
        assert!(!include_path(&dir).exists());
        install(&dir, Path::new("s"), Path::new("e"), false).unwrap();
        sync_include(&dir, Path::new("s2"), Path::new("e")).unwrap();
        assert!(read_ini(&include_path(&dir)).unwrap().contains("statusFile=s2"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
