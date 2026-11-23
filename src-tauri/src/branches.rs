//! Pruning branches on GitHub, and restoring them. The Branches view lists branches from the
//! window, with reads only; deleting and restoring happen here, so the window can't change
//! anything else on GitHub.
//!
//! Before deleting a branch, the app checks that it still points at the commit you saw, so a
//! push since the list loaded is never lost, and that it isn't the default branch. Every pruned
//! branch is remembered for 30 days with its last commit, so you can restore it.

use crate::github::{self, GhError};
use crate::store;
use crate::time::{iso_from_ms, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

const FILE: &str = "pruned-branches.json";
const KEEP_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const MAX_KEPT: usize = 500;
/// At most this many branches in one prune.
pub const MAX_ITEMS: usize = 200;

/// A branch to prune or restore. oid is the commit the branch points at.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct BranchRef {
    pub repo: String,
    pub name: String,
    pub oid: String,
}

/// What happened to one branch.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub repo: String,
    pub name: String,
    pub ok: bool,
    pub error: Option<String>,
}

/// A pruned branch, kept so it can be restored.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Pruned {
    pub host: String,
    pub repo: String,
    pub name: String,
    pub oid: String,
    pub pruned_at: String,
}

/// Whether text is an owner/name repository.
pub fn valid_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let ok = |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)));
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

/// Whether text can be a branch name, following git's rules for ref names.
pub fn valid_branch(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('/')
        && !name.ends_with('/')
        && !name.ends_with('.')
        && !name.ends_with(".lock")
        && !name.contains("..")
        && !name.contains("//")
        && !name.contains("@{")
        && name != "@"
        && !name.split('/').any(|part| part.starts_with('.'))
        && !name.chars().any(|c| c.is_control() || " ~^:?*[\\".contains(c))
}

/// Whether text is a full commit ID.
pub fn valid_oid(oid: &str) -> bool {
    (oid.len() == 40 || oid.len() == 64) && oid.chars().all(|c| c.is_ascii_hexdigit())
}

/// A branch name for a URL path: each part percent-encoded, with the slashes kept.
pub fn encode_ref(name: &str) -> String {
    let mut out = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Checks a list from the window. Returns a message for the first problem.
pub fn check_items(items: &[BranchRef]) -> Result<(), String> {
    if items.is_empty() {
        return Err("No branches selected.".into());
    }
    if items.len() > MAX_ITEMS {
        return Err(format!("Select at most {MAX_ITEMS} branches at a time."));
    }
    for b in items {
        if !valid_repo(&b.repo) || !valid_branch(&b.name) || !valid_oid(&b.oid) {
            return Err(format!("Not a valid branch: {}:{}", b.repo, b.name));
        }
    }
    Ok(())
}

fn by_repo(items: &[BranchRef]) -> BTreeMap<String, Vec<BranchRef>> {
    let mut out: BTreeMap<String, Vec<BranchRef>> = BTreeMap::new();
    for b in items {
        out.entry(b.repo.clone()).or_default().push(b.clone());
    }
    out
}

fn outcome(b: &BranchRef, result: Result<(), String>) -> Outcome {
    Outcome { repo: b.repo.clone(), name: b.name.clone(), ok: result.is_ok(), error: result.err() }
}

async fn default_branch(host: &str, token: &str, repo: &str) -> Result<String, GhError> {
    let (status, body) = github::rest(host, token, &format!("/repos/{repo}"), "action", "application/vnd.github+json").await?;
    match body["default_branch"].as_str() {
        Some(name) if status == 200 => Ok(name.to_string()),
        _ => Err(GhError { message: format!("Could not read {repo} ({status})."), retry_at: None }),
    }
}

/// Deletes one branch after checking it still points at the commit you saw.
async fn prune_one(host: &str, token: &str, b: &BranchRef) -> Result<(), String> {
    let path = format!("/repos/{}/git/ref/heads/{}", b.repo, encode_ref(&b.name));
    let (status, body) = github::rest(host, token, &path, "action", "application/vnd.github+json").await.map_err(|e| e.message)?;
    if status == 404 {
        return Ok(()); // Already gone.
    }
    match body["object"]["sha"].as_str() {
        Some(sha) if sha.eq_ignore_ascii_case(&b.oid) => {}
        Some(_) => return Err("It has new commits since the list loaded. Reload and try again.".into()),
        None => return Err(format!("Could not read the branch ({status}).")),
    }
    let path = format!("/repos/{}/git/refs/heads/{}", b.repo, encode_ref(&b.name));
    github::rest_send(host, token, reqwest::Method::DELETE, &path, serde_json::Value::Null).await.map(|_| ()).map_err(|e| e.message)
}

/// Prunes branches, one repository at a time. Never deletes a repository's default branch.
pub async fn prune(host: &str, token: &str, items: &[BranchRef]) -> Vec<Outcome> {
    let mut out = Vec::new();
    for (repo, branches) in by_repo(items) {
        let default = default_branch(host, token, &repo).await;
        for b in &branches {
            let result = match &default {
                Err(e) => Err(e.message.clone()),
                Ok(d) if *d == b.name => Err("This is the default branch.".into()),
                Ok(_) => prune_one(host, token, b).await,
            };
            out.push(outcome(b, result));
        }
    }
    out
}

/// Creates each branch again at its last commit.
pub async fn restore(host: &str, token: &str, items: &[BranchRef]) -> Vec<Outcome> {
    let mut out = Vec::new();
    for b in items {
        let body = json!({ "ref": format!("refs/heads/{}", b.name), "sha": b.oid });
        let result = github::rest_send(host, token, reqwest::Method::POST, &format!("/repos/{}/git/refs", b.repo), body).await;
        let result = result.map(|_| ()).map_err(|e| {
            if e.message.contains("Reference already exists") {
                "A branch with this name exists again.".to_string()
            } else if e.message.contains("Object does not exist") {
                "GitHub no longer has its last commit.".to_string()
            } else {
                e.message
            }
        });
        out.push(outcome(b, result));
    }
    out
}

// ---------- Recently pruned ----------

fn read_all(dir: &Path) -> Vec<Pruned> {
    store::read_json(dir, FILE)
}

/// Drops records older than 30 days and keeps at most the newest 500.
fn trim(mut list: Vec<Pruned>, now: i64) -> Vec<Pruned> {
    let cutoff = iso_from_ms(now - KEEP_MS);
    list.retain(|p| p.pruned_at >= cutoff);
    list.sort_by(|a, b| b.pruned_at.cmp(&a.pruned_at));
    list.truncate(MAX_KEPT);
    list
}

/// Branches pruned on this host in the last 30 days, newest first.
pub fn recent(dir: &Path, host: &str) -> Vec<Pruned> {
    let host = github::normalize_host(host);
    trim(read_all(dir), now_ms()).into_iter().filter(|p| p.host == host).collect()
}

/// Remembers the branches that were pruned, and forgets the ones restored.
pub fn remember(dir: &Path, host: &str, pruned: &[BranchRef], restored: &[BranchRef]) {
    let host = github::normalize_host(host);
    let at = iso_from_ms(now_ms());
    let same = |p: &Pruned, b: &BranchRef| p.host == host && p.repo == b.repo && p.name == b.name;
    let mut list = read_all(dir);
    list.retain(|p| !pruned.iter().chain(restored).any(|b| same(p, b)));
    list.extend(pruned.iter().map(|b| Pruned { host: host.clone(), repo: b.repo.clone(), name: b.name.clone(), oid: b.oid.clone(), pruned_at: at.clone() }));
    store::write_json(dir, FILE, &trim(list, now_ms()));
}

#[cfg(test)]
mod tests {
    use super::*;

    const OID: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn repo_names() {
        assert!(valid_repo("example-org/example-repo"));
        assert!(valid_repo("o/my.repo"));
        assert!(!valid_repo("o"));
        assert!(!valid_repo("o/r/x"));
        assert!(!valid_repo("o/.."));
        assert!(!valid_repo("o/r?x=1"));
    }

    #[test]
    fn branch_names() {
        for ok in ["main", "feat/add-login", "feature/ui-migration", "191-implement-a-class", "a#b", "ünïcode"] {
            assert!(valid_branch(ok), "{ok}");
        }
        for bad in ["", "/a", "a/", "a..b", "a b", "a~1", "a^", "a:b", "a?", "a*", "a[", "a\\b", "a.lock", "a/.b", "a.", "@", "a@{1}", "a//b"] {
            assert!(!valid_branch(bad), "{bad}");
        }
    }

    #[test]
    fn encodes_branch_paths() {
        assert_eq!(encode_ref("feat/x-1_y.z"), "feat/x-1_y.z");
        assert_eq!(encode_ref("a#b%c"), "a%23b%25c");
        assert_eq!(encode_ref("ü"), "%C3%BC");
    }

    #[test]
    fn checks_lists() {
        let b = |repo: &str, name: &str, oid: &str| BranchRef { repo: repo.into(), name: name.into(), oid: oid.into() };
        assert!(check_items(&[]).is_err());
        assert!(check_items(&[b("o/r", "x", OID)]).is_ok());
        assert!(check_items(&[b("o/r", "x", "abc")]).is_err());
        assert!(check_items(&[b("o", "x", OID)]).is_err());
        assert!(check_items(&vec![b("o/r", "x", OID); MAX_ITEMS + 1]).is_err());
    }

    #[test]
    fn remembers_and_forgets() {
        let dir = std::env::temp_dir().join(format!("mw-branches-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let b = BranchRef { repo: "o/r".into(), name: "x".into(), oid: OID.into() };
        remember(&dir, "https://github.example.edu/", &[b.clone()], &[]);
        let list = recent(&dir, "github.example.edu");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "x");
        assert!(recent(&dir, "github.com").is_empty());
        // Pruning the same branch again keeps one record.
        remember(&dir, "github.example.edu", &[b.clone()], &[]);
        assert_eq!(recent(&dir, "github.example.edu").len(), 1);
        remember(&dir, "github.example.edu", &[], &[b]);
        assert!(recent(&dir, "github.example.edu").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn trims_old_records() {
        let now = 100 * 24 * 60 * 60 * 1000;
        let p = |days: i64| Pruned { pruned_at: iso_from_ms(now - days * 24 * 60 * 60 * 1000), ..Default::default() };
        let kept = trim(vec![p(40), p(1), p(29)], now);
        assert_eq!(kept.len(), 2);
        assert!(kept[0].pruned_at > kept[1].pruned_at);
    }
}
