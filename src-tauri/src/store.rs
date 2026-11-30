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

/// One file write for the background writer, or a request to say when earlier writes are done.
enum Job {
    Write(PathBuf, String, Vec<u8>),
    Flush(std::sync::mpsc::Sender<()>),
}

static WRITER: std::sync::LazyLock<std::sync::Mutex<std::sync::mpsc::Sender<Job>>> = std::sync::LazyLock::new(|| {
    let (tx, rx) = std::sync::mpsc::channel::<Job>();
    std::thread::Builder::new()
        .name("mergewatch-writer".into())
        .spawn(move || {
            while let Ok(job) = rx.recv() {
                // Only the newest copy of each file needs writing.
                let mut jobs = vec![job];
                jobs.extend(rx.try_iter());
                let mut latest: Vec<(PathBuf, String, Vec<u8>)> = Vec::new();
                let mut done = Vec::new();
                for job in jobs {
                    match job {
                        Job::Write(dir, name, bytes) => {
                            latest.retain(|(d, n, _)| !(d == &dir && n == &name));
                            latest.push((dir, name, bytes));
                        }
                        Job::Flush(reply) => done.push(reply),
                    }
                }
                for (dir, name, bytes) in latest {
                    write_bytes(&dir, &name, &bytes);
                }
                for reply in done {
                    let _ = reply.send(());
                }
            }
        })
        .expect("writer thread");
    std::sync::Mutex::new(tx)
});

/// Saves a file in the background, so a caller holding a lock doesn't wait for the disk. Writes
/// happen in order, and only the newest copy of a file is written.
pub fn write_json_later<T: Serialize>(dir: &Path, name: &str, value: &T) {
    let bytes = match serde_json::to_vec_pretty(value) {
        Ok(b) => b,
        Err(e) => return eprintln!("Could not save {name}: {e}"),
    };
    let job = Job::Write(dir.to_path_buf(), name.to_string(), bytes);
    let failed = match WRITER.lock() {
        Ok(tx) => tx.send(job).err().map(|e| e.0),
        Err(_) => Some(job),
    };
    // Without the writer thread, the file is written here instead.
    if let Some(Job::Write(dir, name, bytes)) = failed {
        write_bytes(&dir, &name, &bytes);
    }
}

/// Waits, for up to two seconds, until background writes finish. Called before the app exits.
pub fn flush() {
    let (tx, rx) = std::sync::mpsc::channel();
    let sent = WRITER.lock().map(|w| w.send(Job::Flush(tx)).is_ok()).unwrap_or(false);
    if sent {
        let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
    }
}

fn write_bytes(dir: &Path, name: &str, bytes: &[u8]) {
    let result = (|| -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{name}.tmp"));
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, dir.join(name))
    })();
    if let Err(e) = result {
        eprintln!("Could not save {name}: {e}");
    }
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
