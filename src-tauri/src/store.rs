//! Files in the app's data folder: settings, state, and the analytics cache. Writes go to a
//! temporary file first, so a crash never leaves a half-written file.

use crate::flaky::{Flaky, Seen};
use crate::model::{Event, MergedPr, Snapshot};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub fn read_json<T: DeserializeOwned + Default>(dir: &Path, name: &str) -> T {
    fs::read_to_string(dir.join(name))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn write_json<T: Serialize>(dir: &Path, name: &str, value: &T) {
    let result = (|| -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let target: PathBuf = dir.join(name);
        let tmp = dir.join(format!("{name}.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
        fs::rename(tmp, target)
    })();
    if let Err(e) = result {
        eprintln!("Could not save {name}: {e}");
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Snooze {
    /// When the snooze ends. None means muted until the PR closes.
    pub until: Option<String>,
}

/// What the app remembers between checks and between runs.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersistState {
    pub host: Option<String>,
    pub viewer: Option<String>,
    pub snapshot: Option<BTreeMap<String, Snapshot>>,
    /// PR ID to the number of updates not yet seen.
    pub unread: BTreeMap<String, i64>,
    /// Very recent events held back briefly, so a burst arrives as one notification.
    pub pending: Vec<Event>,
    pub activity: Vec<Event>,
    pub people: BTreeMap<String, String>,
    pub snoozed: BTreeMap<String, Snooze>,
    /// Notifications held during quiet hours.
    pub quiet_queue: Vec<Event>,
    /// Your PRs merged within the Merged list's window, newest first.
    pub merged: Vec<MergedPr>,
    /// Check results per PR on its latest commit, to spot flaky checks.
    pub checks_seen: BTreeMap<String, Seen>,
    /// Flaky counts by "owner/repo|check name".
    pub flaky: BTreeMap<String, Flaky>,
}
