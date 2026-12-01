//! GitHub API access for github.com and GitHub Enterprise Server. The PR list uses one GraphQL
//! request per check. Every request that reaches GitHub is counted by purpose.

use crate::model::{AutoMerge, BranchRules, Check, Comment, FailedCheck, MergedPr, Pr, Review, Thread, ThreadComment};
use crate::usage;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::LazyLock;
use std::time::Duration;

/// "https://github.example.edu/" becomes "github.example.edu"; empty becomes "github.com".
pub fn normalize_host(host: &str) -> String {
    let h = host.trim();
    let h = h.strip_prefix("https://").or_else(|| h.strip_prefix("http://")).unwrap_or(h);
    let h = h.trim_end_matches('/');
    if h.is_empty() { "github.com".to_string() } else { h.to_string() }
}

pub fn is_dot_com(host: &str) -> bool {
    matches!(normalize_host(host).to_lowercase().as_str(), "github.com" | "www.github.com" | "api.github.com")
}

pub fn graphql_endpoint(host: &str) -> String {
    if is_dot_com(host) { "https://api.github.com/graphql".into() } else { format!("https://{}/api/graphql", normalize_host(host)) }
}

pub fn rest_base(host: &str) -> String {
    if is_dot_com(host) { "https://api.github.com".into() } else { format!("https://{}/api/v3", normalize_host(host)) }
}

/// The web origin that links must point at.
pub fn web_origin(host: &str) -> String {
    if is_dot_com(host) { "https://github.com".into() } else { format!("https://{}", normalize_host(host)) }
}

#[derive(Debug, Clone)]
pub struct GhError {
    pub message: String,
    /// When to try again, in milliseconds, after a rate limit.
    pub retry_at: Option<i64>,
}

impl fmt::Display for GhError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl GhError {
    fn new(message: impl Into<String>) -> Self {
        GhError { message: message.into(), retry_at: None }
    }
}

/// Reads a token from GitHub CLI: `gh auth token --hostname <host>`.
pub async fn token_from_gh_cli(host: &str) -> Result<String, GhError> {
    let h = if is_dot_com(host) { "github.com".to_string() } else { normalize_host(host) };
    let result = tauri::async_runtime::spawn_blocking({
        let h = h.clone();
        move || {
            let mut cmd = std::process::Command::new("gh");
            cmd.args(["auth", "token", "--hostname", &h]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.output()
        }
    })
    .await
    .map_err(|e| GhError::new(e.to_string()))?;
    match result {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(GhError::new(
            "GitHub CLI (gh) was not found. Install it, or switch the token source to a personal access token.",
        )),
        Err(e) => Err(GhError::new(e.to_string())),
        Ok(out) if !out.status.success() => Err(GhError::new(format!(
            "GitHub CLI has no token for {h}. Run \"gh auth login --hostname {h}\". {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))),
        Ok(out) => {
            let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if token.is_empty() { Err(GhError::new(format!("GitHub CLI returned an empty token for {h}."))) } else { Ok(token) }
        }
    }
}

/// Set when GitHub rejects a token, so the engine reads a new one instead of its cached copy.
pub static TOKEN_REJECTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn rejected() -> GhError {
    TOKEN_REJECTED.store(true, std::sync::atomic::Ordering::Relaxed);
    GhError::new("GitHub rejected the token (401). Check the token or sign in again.")
}

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent("mergewatch")
        .timeout(Duration::from_secs(30))
        .build()
        .expect("HTTP client")
});

fn rate_limit_error(res: &reqwest::Response, label: &str) -> GhError {
    let header = |name: &str| res.headers().get(name).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<i64>().ok());
    let retry_at = header("retry-after")
        .map(|s| crate::time::now_ms() + s * 1000)
        .or_else(|| header("x-ratelimit-reset").map(|s| s * 1000));
    GhError { message: format!("GitHub {label} rate limit or permission error ({}).", res.status().as_u16()), retry_at }
}

async fn send(req: reqwest::RequestBuilder, url: &str, purpose: &str) -> Result<reqwest::Response, GhError> {
    let res = req.send().await.map_err(|e| {
        let host = reqwest::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
        GhError::new(format!("Cannot reach {host}: {e}"))
    })?;
    usage::record(purpose);
    // MW_LOG_REQUESTS=1 prints each request, for checking what a check costs.
    if std::env::var("MW_LOG_REQUESTS").is_ok_and(|v| v == "1") {
        eprintln!("{} {purpose} {} {url}", crate::time::now_iso(), res.status().as_u16());
    }
    Ok(res)
}

/// Runs a GraphQL request and returns its data. With strict, any error fails, as changes must.
pub async fn graphql(host: &str, token: &str, query: &str, variables: Value, purpose: &str, strict: bool) -> Result<Value, GhError> {
    let url = graphql_endpoint(host);
    if std::env::var("MW_LOG_REQUESTS").is_ok_and(|v| v == "1") {
        let first = query.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
        eprintln!("graphql: {}", first.chars().take(70).collect::<String>());
    }
    let req = CLIENT.post(&url).bearer_auth(token).json(&json!({ "query": query, "variables": variables }));
    let res = send(req, &url, purpose).await?;
    match res.status().as_u16() {
        401 => return Err(rejected()),
        403 | 429 => return Err(rate_limit_error(&res, "GraphQL")),
        s if !(200..300).contains(&s) => return Err(GhError::new(format!("GitHub returned HTTP {s}."))),
        _ => {}
    }
    let body: Value = res.json().await.map_err(|e| GhError::new(e.to_string()))?;
    let errors: Vec<String> = body["errors"].as_array().into_iter().flatten().filter_map(|e| e["message"].as_str().map(str::to_string)).collect();
    if !errors.is_empty() && (strict || body["data"].is_null()) {
        return Err(GhError::new(errors.join("; ")));
    }
    Ok(body["data"].clone())
}

fn read_error(res: &reqwest::Response) -> Option<GhError> {
    match res.status().as_u16() {
        401 => Some(rejected()),
        403 | 429 => Some(rate_limit_error(res, "REST")),
        _ => None,
    }
}

/// GET on a REST path. Returns the status and body; 202 means GitHub is still computing.
pub async fn rest(host: &str, token: &str, path: &str, purpose: &str, accept: &str) -> Result<(u16, Value), GhError> {
    let (status, text) = rest_text(host, token, path, purpose, accept).await?;
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

/// GET on a REST path, returning the body as text, such as a job log.
pub async fn rest_text(host: &str, token: &str, path: &str, purpose: &str, accept: &str) -> Result<(u16, String), GhError> {
    let url = format!("{}{}", rest_base(host), path);
    let req = CLIENT.get(&url).bearer_auth(token).header("Accept", accept);
    let res = send(req, &url, purpose).await?;
    if let Some(e) = read_error(&res) {
        return Err(e);
    }
    let status = res.status().as_u16();
    Ok((status, res.text().await.unwrap_or_default()))
}

/// A REST change, such as POST or PUT. Fails unless GitHub answers with a 2xx status.
pub async fn rest_send(host: &str, token: &str, method: reqwest::Method, path: &str, body: Value) -> Result<Value, GhError> {
    let url = format!("{}{}", rest_base(host), path);
    let mut req = CLIENT.request(method, &url).bearer_auth(token).header("Accept", "application/vnd.github+json");
    // A DELETE has no body.
    if !body.is_null() {
        req = req.json(&body);
    }
    let res = send(req, &url, "action").await?;
    let status = res.status().as_u16();
    let text = res.text().await.unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        return Ok(value);
    }
    let message = value["message"].as_str().unwrap_or("").to_string();
    Err(GhError::new(match status {
        401 => rejected().message,
        403 | 404 if message.is_empty() => format!("GitHub refused the change ({status}). The token might not have write access."),
        _ if message.is_empty() => format!("GitHub returned HTTP {status}."),
        _ => format!("{message} ({status})."),
    }))
}

const USER: &str = "login ... on User { id name }";

/// Review threads for some PRs. GitHub prices a query by the most it could return, so threads
/// inside the PR search would cost about 50 points per check. Asked separately, only for PRs that
/// changed, they cost a point or two. GitHub doesn't charge for how many comments each thread
/// returns, only for how many threads, so every comment's text comes at no extra cost.
const THREADS_QUERY: &str = r#"
query($ids: [ID!]!) {
  nodes(ids: $ids) { ... on PullRequest { id
    reviewThreads(first: 50) { nodes {
      id isResolved isOutdated path line viewerCanResolve
      comments(first: 50) { totalCount nodes { bodyText createdAt url author { login } pullRequestReview { id } } }
      latest: comments(last: 1) { nodes { createdAt author { login } } }
    } }
  } }
}"#;

/// Unresolved review threads for each PR, by PR ID, 20 PRs per request.
pub async fn fetch_threads(host: &str, token: &str, ids: &[String]) -> Result<BTreeMap<String, Vec<Thread>>, GhError> {
    let mut out = BTreeMap::new();
    for chunk in ids.chunks(20) {
        let data = graphql(host, token, THREADS_QUERY, json!({ "ids": chunk }), "check", false).await?;
        for n in data["nodes"].as_array().into_iter().flatten() {
            if let Some(id) = n["id"].as_str() {
                out.insert(id.to_string(), open_threads(n));
            }
        }
    }
    Ok(out)
}

fn pr_fields() -> String {
    format!(
        r#"
  ... on PullRequest {{
    id number title url isDraft state createdAt updatedAt reviewDecision mergeable mergeStateStatus viewerCanUpdate
    additions deletions changedFiles headRefName baseRefName isCrossRepository
    viewerCanEnableAutoMerge viewerCanDisableAutoMerge
    autoMergeRequest {{ mergeMethod enabledBy {{ login }} }}
    repository {{ nameWithOwner mergeCommitAllowed squashMergeAllowed rebaseMergeAllowed viewerDefaultMergeMethod autoMergeAllowed }}
    author {{ {USER} }}
    labels(first: 10) {{ nodes {{ name }} }}
    comments(last: 30) {{ totalCount nodes {{ id createdAt url bodyText author {{ {USER} }} }} }}
    reviews(last: 30) {{ totalCount nodes {{ id state submittedAt url bodyText author {{ {USER} }} comments {{ totalCount }} commit {{ oid }} }} }}
    reviewRequests(first: 10) {{ nodes {{ asCodeOwner requestedReviewer {{ ... on User {{ id login name }} ... on Team {{ teamName: name }} }} }} }}
    timelineItems(itemTypes: [REVIEW_REQUESTED_EVENT], last: 20) {{ nodes {{ ... on ReviewRequestedEvent {{
      createdAt actor {{ login }} requestedReviewer {{ ... on User {{ login }} ... on Team {{ teamName: name }} }}
    }} }} }}
    commits(last: 1) {{ nodes {{ commit {{ oid committedDate messageHeadline author {{ name user {{ login }} }} statusCheckRollup {{ state {COUNTS} contexts(first: 30) {{ nodes {{
      __typename
      ... on CheckRun {{ name conclusion status detailsUrl databaseId }}
      ... on StatusContext {{ context state targetUrl }}
    }} }} }} }} }} }}
  }}"#
    )
}

/// How many checks on the latest commit are in each state. Asked for by both the full and the
/// light query, so a check that finishes changes the fingerprint even when the overall state
/// doesn't.
const COUNTS: &str = "counts: contexts { checkRunCountsByState { state count } statusContextCountsByState { state count } }";

/// The fields that tell whether a PR changed. A check asks only for these, then for the full
/// fields of the PRs whose fingerprint changed.
const LIGHT_FIELDS: &str = r#"
  ... on PullRequest {
    id updatedAt mergeable mergeStateStatus reviewDecision isDraft
    commits(last: 1) { nodes { commit { oid statusCheckRollup { state COUNTS } } } }
  }"#;

/// The three PR searches, each asking for `fields`.
fn search_query(fields: &str) -> String {
    format!(
        r#"
query($mine: String!, $review: String!, $reviewed: String!, $withReview: Boolean!) {{
  viewer {{ login name }}
  rateLimit {{ cost remaining limit resetAt }}
  mine: search(query: $mine, type: ISSUE, first: 50) {{ nodes {{ {fields} }} }}
  review: search(query: $review, type: ISSUE, first: 50) @include(if: $withReview) {{ nodes {{ {fields} }} }}
  reviewed: search(query: $reviewed, type: ISSUE, first: 30) @include(if: $withReview) {{ nodes {{ {fields} }} }}
}}"#
    )
}

fn pr_query() -> String {
    search_query(&pr_fields())
}

fn light_query() -> String {
    search_query(&LIGHT_FIELDS.replace("COUNTS", COUNTS))
}

const STATE_QUERY: &str = r#"
query($ids: [ID!]!) {
  nodes(ids: $ids) { ... on PullRequest {
    id number title url state merged mergedAt headRefName baseRefName repository { nameWithOwner }
    mergedBy { login ... on User { name } }
    mergeCommit { oid }
  } }
}"#;

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn opt(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

fn collect_people(people: &mut BTreeMap<String, String>, actor: &Value) {
    if let (Some(login), Some(name)) = (actor["login"].as_str(), actor["name"].as_str()) {
        if !name.is_empty() {
            people.insert(login.to_string(), name.to_string());
        }
    }
}

fn collect_ids(ids: &mut BTreeMap<String, String>, actor: &Value) {
    if let (Some(login), Some(id)) = (actor["login"].as_str(), actor["id"].as_str()) {
        ids.insert(login.to_string(), id.to_string());
    }
}

const FAILED_CHECK: [&str; 6] = ["FAILURE", "TIMED_OUT", "CANCELLED", "ACTION_REQUIRED", "STARTUP_FAILURE", "ERROR"];

/// The workflow run and job IDs from a GitHub Actions link such as
/// ".../actions/runs/1333444/job/2884858".
pub fn actions_ids(url: &str) -> (Option<i64>, Option<i64>) {
    let number_after = |marker: &str| -> Option<i64> {
        let rest = &url[url.find(marker)? + marker.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    };
    let run = number_after("/actions/runs/");
    let job = number_after("/job/").or_else(|| number_after("/jobs/"));
    (run, job.filter(|_| run.is_some()))
}

/// Failed checks on the latest commit, without duplicates.
pub fn failed_checks(rollup: &Value) -> Vec<FailedCheck> {
    let mut out: Vec<FailedCheck> = Vec::new();
    for c in rollup["contexts"]["nodes"].as_array().into_iter().flatten() {
        let status = if c["__typename"] == "CheckRun" { c["conclusion"].as_str() } else { c["state"].as_str() };
        if !status.is_some_and(|st| FAILED_CHECK.contains(&st)) {
            continue;
        }
        let name = c["name"].as_str().or(c["context"].as_str()).unwrap_or("Check").to_string();
        let url = c["detailsUrl"].as_str().or(c["targetUrl"].as_str()).map(str::to_string);
        if out.iter().any(|x| x.name == name && x.url == url) {
            continue;
        }
        let (run_id, job_id) = url.as_deref().map(actions_ids).unwrap_or((None, None));
        out.push(FailedCheck { name, url, run_id, job_id, flaky: 0 });
    }
    out
}

/// Every check on the latest commit, in GitHub's order. A name that appears twice, such as a
/// check run again, keeps its last state.
pub fn checks(rollup: &Value) -> Vec<Check> {
    let mut out: Vec<Check> = Vec::new();
    for c in rollup["contexts"]["nodes"].as_array().into_iter().flatten() {
        let (name, state, url) = if c["__typename"] == "CheckRun" {
            let state = match (c["status"].as_str(), c["conclusion"].as_str()) {
                (Some("COMPLETED"), Some(st)) if FAILED_CHECK.contains(&st) => "FAILURE",
                (Some("COMPLETED"), Some("SKIPPED" | "NEUTRAL" | "STALE")) => "SKIPPED",
                (Some("COMPLETED"), _) => "SUCCESS",
                _ => "PENDING",
            };
            (c["name"].as_str(), state, c["detailsUrl"].as_str())
        } else {
            let state = match c["state"].as_str() {
                Some("SUCCESS") => "SUCCESS",
                Some(st) if FAILED_CHECK.contains(&st) => "FAILURE",
                _ => "PENDING",
            };
            (c["context"].as_str(), state, c["targetUrl"].as_str())
        };
        let Some(name) = name else { continue };
        let check = Check { name: name.to_string(), state: state.to_string(), url: url.map(str::to_string) };
        match out.iter_mut().find(|x| x.name == check.name) {
            Some(existing) => *existing = check,
            None => out.push(check),
        }
    }
    out
}

/// Each check's state on the latest commit: SUCCESS, FAILURE, or PENDING. Skipped and neutral
/// checks count as passing.
pub fn check_states(rollup: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for c in rollup["contexts"]["nodes"].as_array().into_iter().flatten() {
        let (name, state) = if c["__typename"] == "CheckRun" {
            let state = match (c["status"].as_str(), c["conclusion"].as_str()) {
                (Some("COMPLETED"), Some(st)) if FAILED_CHECK.contains(&st) => "FAILURE",
                (Some("COMPLETED"), _) => "SUCCESS",
                _ => "PENDING",
            };
            (c["name"].as_str(), state)
        } else {
            let state = match c["state"].as_str() {
                Some("SUCCESS") => "SUCCESS",
                Some(st) if FAILED_CHECK.contains(&st) => "FAILURE",
                _ => "PENDING",
            };
            (c["context"].as_str(), state)
        };
        if let Some(name) = name {
            out.insert(name.to_string(), state.to_string());
        }
    }
    out
}

/// Collapses whitespace and shortens text to about `max` characters.
pub fn shorten(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

/// The longest comment text kept, in characters. Longer text ends with an ellipsis, and the
/// window links to GitHub for the rest.
pub const MAX_BODY: usize = 4000;

/// Tidies comment text and clips it to about `max` characters, keeping line breaks: trims each
/// line's end, and keeps at most one blank line in a row.
pub fn clip(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in text.trim().lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
    }
    if out.chars().count() <= max {
        return out;
    }
    let cut: String = out.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

fn body_of(v: &Value) -> String {
    clip(v["bodyText"].as_str().unwrap_or(""), MAX_BODY)
}

/// Unresolved review threads, oldest first.
pub fn open_threads(node: &Value) -> Vec<Thread> {
    let mut out = Vec::new();
    for t in node["reviewThreads"]["nodes"].as_array().into_iter().flatten() {
        if t["isResolved"].as_bool().unwrap_or(true) {
            continue;
        }
        let first = &t["comments"]["nodes"][0];
        let latest = &t["latest"]["nodes"][0];
        let comments = t["comments"]["nodes"].as_array().into_iter().flatten().map(|c| ThreadComment {
            author: c["author"]["login"].as_str().unwrap_or("ghost").into(),
            body: body_of(c),
            created_at: s(&c["createdAt"]),
            url: opt(&c["url"]),
            review_id: opt(&c["pullRequestReview"]["id"]),
        }).collect();
        out.push(Thread {
            id: s(&t["id"]),
            path: s(&t["path"]),
            line: t["line"].as_i64(),
            author: first["author"]["login"].as_str().unwrap_or("ghost").into(),
            body: body_of(first),
            url: opt(&first["url"]),
            created_at: s(&first["createdAt"]),
            last_author: latest["author"]["login"].as_str().unwrap_or("ghost").into(),
            last_at: s(&latest["createdAt"]),
            replies: (t["comments"]["totalCount"].as_i64().unwrap_or(1) - 1).max(0),
            outdated: t["isOutdated"].as_bool().unwrap_or(false),
            viewer_can_resolve: t["viewerCanResolve"].as_bool().unwrap_or(false),
            comments,
        });
    }
    out
}

/// When each reviewer or team was last asked to review, and who asked.
pub fn request_times(node: &Value) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let mut at_by: BTreeMap<String, String> = BTreeMap::new();
    let mut asked_by: BTreeMap<String, String> = BTreeMap::new();
    for e in node["timelineItems"]["nodes"].as_array().into_iter().flatten() {
        let who = e["requestedReviewer"]["login"].as_str().or(e["requestedReviewer"]["teamName"].as_str());
        if let (Some(who), Some(at)) = (who, e["createdAt"].as_str()) {
            if at_by.get(who).is_none_or(|prev| at > prev.as_str()) {
                at_by.insert(who.to_string(), at.to_string());
                match e["actor"]["login"].as_str() {
                    Some(actor) => asked_by.insert(who.to_string(), actor.to_string()),
                    None => asked_by.remove(who),
                };
            }
        }
    }
    (at_by, asked_by)
}

/// The merge methods a repository allows, in GitHub's order.
pub fn merge_methods(repo: &Value) -> Vec<String> {
    [("mergeCommitAllowed", "MERGE"), ("squashMergeAllowed", "SQUASH"), ("rebaseMergeAllowed", "REBASE")]
        .iter()
        .filter(|(field, _)| repo[*field].as_bool().unwrap_or(false))
        .map(|(_, method)| method.to_string())
        .collect()
}

pub fn normalize_pr(node: &Value, relation: &str) -> Pr {
    let mut people = BTreeMap::new();
    let mut user_ids = BTreeMap::new();
    collect_people(&mut people, &node["author"]);
    let comments: Vec<Comment> = node["comments"]["nodes"].as_array().into_iter().flatten().map(|c| {
        collect_people(&mut people, &c["author"]);
        Comment { id: s(&c["id"]), author: c["author"]["login"].as_str().unwrap_or("ghost").into(), created_at: s(&c["createdAt"]), url: opt(&c["url"]), body: body_of(c) }
    }).collect();
    let reviews: Vec<Review> = node["reviews"]["nodes"].as_array().into_iter().flatten().map(|r| {
        collect_people(&mut people, &r["author"]);
        collect_ids(&mut user_ids, &r["author"]);
        Review {
            id: s(&r["id"]),
            state: s(&r["state"]),
            author: r["author"]["login"].as_str().unwrap_or("ghost").into(),
            submitted_at: opt(&r["submittedAt"]),
            url: opt(&r["url"]),
            comment_count: r["comments"]["totalCount"].as_i64().unwrap_or(0),
            commit_oid: opt(&r["commit"]["oid"]),
            body: body_of(r),
        }
    }).collect();
    let mut requested = Vec::new();
    let mut code_owners = Vec::new();
    for n in node["reviewRequests"]["nodes"].as_array().into_iter().flatten() {
        let who = &n["requestedReviewer"];
        collect_people(&mut people, who);
        collect_ids(&mut user_ids, who);
        if let Some(name) = who["login"].as_str().or(who["teamName"].as_str()) {
            requested.push(name.to_string());
            if n["asCodeOwner"].as_bool().unwrap_or(false) {
                code_owners.push(name.to_string());
            }
        }
    }
    let labels = node["labels"]["nodes"].as_array().into_iter().flatten().filter_map(|l| l["name"].as_str().map(str::to_string)).collect();
    let commit = &node["commits"]["nodes"][0]["commit"];
    let rollup = &commit["statusCheckRollup"];
    let (requested_at, requested_by) = request_times(node);
    let auto = &node["autoMergeRequest"];
    Pr {
        id: s(&node["id"]),
        number: node["number"].as_i64().unwrap_or(0),
        title: s(&node["title"]),
        url: s(&node["url"]),
        is_draft: node["isDraft"].as_bool().unwrap_or(false),
        repo: s(&node["repository"]["nameWithOwner"]),
        author: node["author"]["login"].as_str().unwrap_or("ghost").into(),
        created_at: s(&node["createdAt"]),
        updated_at: s(&node["updatedAt"]),
        review_decision: opt(&node["reviewDecision"]),
        ci_state: opt(&rollup["state"]),
        last_commit_at: opt(&commit["committedDate"]),
        head_oid: opt(&commit["oid"]),
        head_ref: s(&node["headRefName"]),
        base_ref: s(&node["baseRefName"]),
        last_commit_message: s(&commit["messageHeadline"]),
        last_commit_author: commit["author"]["user"]["login"].as_str().or(commit["author"]["name"].as_str()).unwrap_or("").to_string(),
        mergeable: node["mergeable"].as_str().unwrap_or("UNKNOWN").into(),
        merge_state: node["mergeStateStatus"].as_str().unwrap_or("UNKNOWN").into(),
        cross_repo: node["isCrossRepository"].as_bool().unwrap_or(false),
        labels,
        code_owners,
        threads: open_threads(node),
        check_states: check_states(rollup),
        checks: checks(rollup),
        additions: node["additions"].as_i64().unwrap_or(0),
        deletions: node["deletions"].as_i64().unwrap_or(0),
        changed_files: node["changedFiles"].as_i64().unwrap_or(0),
        comment_count: node["comments"]["totalCount"].as_i64().unwrap_or(0),
        comments,
        reviews,
        requested_reviewers: requested,
        requested_at,
        requested_by,
        merge_methods: merge_methods(&node["repository"]),
        default_merge_method: opt(&node["repository"]["viewerDefaultMergeMethod"]),
        auto_merge_allowed: node["repository"]["autoMergeAllowed"].as_bool().unwrap_or(false),
        auto_merge: auto.is_object().then(|| AutoMerge {
            method: s(&auto["mergeMethod"]),
            enabled_by: auto["enabledBy"]["login"].as_str().unwrap_or("").to_string(),
        }),
        viewer_can_enable_auto_merge: node["viewerCanEnableAutoMerge"].as_bool().unwrap_or(false),
        viewer_can_disable_auto_merge: node["viewerCanDisableAutoMerge"].as_bool().unwrap_or(false),
        failed_checks: failed_checks(rollup),
        user_ids,
        viewer_can_update: node["viewerCanUpdate"].as_bool().unwrap_or(false),
        people,
        relation: relation.to_string(),
        ..Default::default()
    }
}

pub struct PrList {
    pub viewer: String,
    pub viewer_name: String,
    pub rate_limit: Option<Value>,
    pub prs: Vec<Pr>,
    pub people: BTreeMap<String, String>,
}

/// Search results before they become PRs: who you are, the points left, and each PR's node with
/// its relation, in list order: your PRs, then review requests, then PRs you reviewed. A PR can
/// be in more than one list.
pub struct PrNodes {
    pub viewer: String,
    pub viewer_name: String,
    pub rate_limit: Option<Value>,
    pub nodes: Vec<(String, Value)>,
}

async fn search_prs(host: &str, token: &str, query: &str, include_review_requests: bool, purpose: &str) -> Result<PrNodes, GhError> {
    let data = graphql(host, token, query, json!({
        "mine": "is:pr is:open author:@me archived:false sort:updated-desc",
        "review": "is:pr is:open review-requested:@me archived:false sort:updated-desc",
        "reviewed": "is:pr is:open reviewed-by:@me -author:@me archived:false sort:updated-desc",
        "withReview": include_review_requests,
    }), purpose, false).await?;
    let mut nodes = Vec::new();
    for (list, relation) in [("mine", "author"), ("review", "review-requested"), ("reviewed", "reviewed")] {
        for n in data[list]["nodes"].as_array().into_iter().flatten() {
            if n["id"].is_string() {
                nodes.push((relation.to_string(), n.clone()));
            }
        }
    }
    Ok(PrNodes {
        viewer: s(&data["viewer"]["login"]),
        viewer_name: s(&data["viewer"]["name"]),
        rate_limit: (!data["rateLimit"].is_null()).then(|| data["rateLimit"].clone()),
        nodes,
    })
}

/// Your open PRs with every field. When review requests are on, also PRs that request your
/// review, and other people's open PRs you reviewed, so they stay in the list after your review
/// until they close.
pub async fn fetch_pr_nodes(host: &str, token: &str, include_review_requests: bool, purpose: &str) -> Result<PrNodes, GhError> {
    search_prs(host, token, &pr_query(), include_review_requests, purpose).await
}

/// The same searches as fetch_pr_nodes, with only the fields that fingerprint() reads. It costs
/// about 1 point instead of about 9.
pub async fn fetch_pr_light(host: &str, token: &str, include_review_requests: bool, purpose: &str) -> Result<PrNodes, GhError> {
    search_prs(host, token, &light_query(), include_review_requests, purpose).await
}

/// Every field of some PRs, by ID, 25 per request.
pub async fn fetch_pr_details(host: &str, token: &str, ids: &[String], purpose: &str) -> Result<BTreeMap<String, Value>, GhError> {
    let query = format!("query($ids: [ID!]!) {{ nodes(ids: $ids) {{ {} }} }}", pr_fields());
    let mut out = BTreeMap::new();
    for chunk in ids.chunks(25) {
        let data = graphql(host, token, &query, json!({ "ids": chunk }), purpose, false).await?;
        for n in data["nodes"].as_array().into_iter().flatten() {
            if let Some(id) = n["id"].as_str() {
                out.insert(id.to_string(), n.clone());
            }
        }
    }
    Ok(out)
}

/// What changes when a PR does: its update time, merge state, review decision, draft state,
/// latest commit, and how many of its checks are in each state. Works on light and full nodes.
pub fn fingerprint(n: &Value) -> String {
    let commit = &n["commits"]["nodes"][0]["commit"];
    let rollup = &commit["statusCheckRollup"];
    let mut counts = Vec::new();
    for kind in ["checkRunCountsByState", "statusContextCountsByState"] {
        for c in rollup["counts"][kind].as_array().into_iter().flatten() {
            let count = c["count"].as_i64().unwrap_or(0);
            if count > 0 {
                counts.push(format!("{}={count}", s(&c["state"])));
            }
        }
    }
    counts.sort();
    [
        s(&n["updatedAt"]),
        s(&n["mergeable"]),
        s(&n["mergeStateStatus"]),
        s(&n["reviewDecision"]),
        n["isDraft"].as_bool().unwrap_or(false).to_string(),
        s(&commit["oid"]),
        s(&rollup["state"]),
        counts.join(","),
    ]
    .join("|")
}

/// Turns full nodes into PRs. A PR in more than one list keeps the first: a new request after
/// your review counts as a request.
pub fn build_pr_list(found: PrNodes) -> PrList {
    let mut prs: Vec<Pr> = Vec::new();
    for (relation, n) in &found.nodes {
        if n["id"].as_str().is_some_and(|id| !prs.iter().any(|p| p.id == id)) {
            prs.push(normalize_pr(n, relation));
        }
    }
    let mut people = BTreeMap::new();
    if !found.viewer_name.is_empty() {
        people.insert(found.viewer.clone(), found.viewer_name.clone());
    }
    for p in &prs {
        people.extend(p.people.clone());
    }
    PrList { viewer: found.viewer, viewer_name: found.viewer_name, rate_limit: found.rate_limit, prs, people }
}

/// Your open PRs with every field, in one request.
pub async fn fetch_pull_requests(host: &str, token: &str, include_review_requests: bool, purpose: &str) -> Result<PrList, GhError> {
    Ok(build_pr_list(fetch_pr_nodes(host, token, include_review_requests, purpose).await?))
}

/// Looks up PRs that left the open list, to tell merged from closed.
pub async fn fetch_pr_states(host: &str, token: &str, ids: &[String]) -> Result<Vec<Value>, GhError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let data = graphql(host, token, STATE_QUERY, json!({ "ids": ids }), "check", false).await?;
    Ok(data["nodes"].as_array().cloned().unwrap_or_default().into_iter().filter(|n| !n.is_null()).collect())
}

/// A merged PR from a GraphQL node, or None when the node isn't a merged PR.
pub fn merged_from(node: &Value) -> Option<MergedPr> {
    let merged_at = node["mergedAt"].as_str()?;
    Some(MergedPr {
        id: s(&node["id"]),
        repo: s(&node["repository"]["nameWithOwner"]),
        number: node["number"].as_i64().unwrap_or(0),
        title: s(&node["title"]),
        url: s(&node["url"]),
        merged_at: merged_at.to_string(),
        merged_by: node["mergedBy"]["login"].as_str().map(str::to_string),
        head_ref: s(&node["headRefName"]),
        base_ref: s(&node["baseRefName"]),
        merge_commit: opt(&node["mergeCommit"]["oid"]),
        ..Default::default()
    })
}

const MERGED_QUERY: &str = r#"
query($q: String!) {
  search(query: $q, type: ISSUE, first: 100) {
    nodes { ... on PullRequest {
      id number title url mergedAt headRefName baseRefName repository { nameWithOwner }
      mergedBy { login ... on User { name } }
      mergeCommit { oid }
    } }
  }
}"#;

/// Your PRs merged since a date (YYYY-MM-DD), newest first, with the people who merged them.
/// This catches merges that happened while the app was closed.
pub async fn fetch_merged(host: &str, token: &str, since: &str) -> Result<(Vec<MergedPr>, BTreeMap<String, String>), GhError> {
    let q = format!("is:pr author:@me is:merged merged:>={since} sort:updated-desc");
    let data = graphql(host, token, MERGED_QUERY, json!({ "q": q }), "check", false).await?;
    let mut people = BTreeMap::new();
    let mut out = Vec::new();
    for n in data["search"]["nodes"].as_array().into_iter().flatten() {
        collect_people(&mut people, &n["mergedBy"]);
        if let Some(m) = merged_from(n) {
            out.push(m);
        }
    }
    Ok((out, people))
}

const REQUEST_REVIEWS: &str = r#"
mutation($pr: ID!, $users: [ID!]!) {
  requestReviews(input: { pullRequestId: $pr, userIds: $users, union: true }) { pullRequest { id } }
}"#;
const MARK_READY: &str = r#"
mutation($pr: ID!) { markPullRequestReadyForReview(input: { pullRequestId: $pr }) { pullRequest { id isDraft } } }"#;
const CONVERT_TO_DRAFT: &str = r#"
mutation($pr: ID!) { convertPullRequestToDraft(input: { pullRequestId: $pr }) { pullRequest { id isDraft } } }"#;

/// Asks these users (node IDs) to review again, keeping the reviewers already requested.
pub async fn request_reviews(host: &str, token: &str, pr_id: &str, user_ids: &[String]) -> Result<(), GhError> {
    if user_ids.is_empty() {
        return Ok(());
    }
    graphql(host, token, REQUEST_REVIEWS, json!({ "pr": pr_id, "users": user_ids }), "action", true).await.map(|_| ())
}

/// Turns a PR into a draft, or marks a draft ready for review.
pub async fn set_draft(host: &str, token: &str, pr_id: &str, draft: bool) -> Result<(), GhError> {
    let query = if draft { CONVERT_TO_DRAFT } else { MARK_READY };
    graphql(host, token, query, json!({ "pr": pr_id }), "action", true).await.map(|_| ())
}

const RESOLVE_THREAD: &str = r#"
mutation($id: ID!) { resolveReviewThread(input: { threadId: $id }) { thread { id isResolved } } }"#;
const RETARGET: &str = r#"
mutation($pr: ID!, $base: String!) { updatePullRequest(input: { pullRequestId: $pr, baseRefName: $base }) { pullRequest { id baseRefName } } }"#;

const REVIEW: &str = r#"
mutation($pr: ID!, $event: PullRequestReviewEvent!, $body: String, $commit: GitObjectID) {
  addPullRequestReview(input: { pullRequestId: $pr, event: $event, body: $body, commitOID: $commit }) { pullRequestReview { id state } }
}"#;

/// Submits a review: APPROVE, REQUEST_CHANGES, or COMMENT. commit pins the review to the commit
/// the user saw, so GitHub refuses it when someone pushed since the last check.
pub async fn submit_review(host: &str, token: &str, pr_id: &str, event: &str, body: &str, commit: Option<&str>) -> Result<(), GhError> {
    let body = if body.trim().is_empty() { Value::Null } else { json!(body) };
    graphql(host, token, REVIEW, json!({ "pr": pr_id, "event": event, "body": body, "commit": commit }), "action", true).await.map(|_| ())
}

const MERGE: &str = r#"
mutation($pr: ID!, $method: PullRequestMergeMethod!, $head: GitObjectID) {
  mergePullRequest(input: { pullRequestId: $pr, mergeMethod: $method, expectedHeadOid: $head }) { pullRequest { id merged } }
}"#;
const ENABLE_AUTO_MERGE: &str = r#"
mutation($pr: ID!, $method: PullRequestMergeMethod!) {
  enablePullRequestAutoMerge(input: { pullRequestId: $pr, mergeMethod: $method }) { pullRequest { id } }
}"#;
const DISABLE_AUTO_MERGE: &str = r#"
mutation($pr: ID!) { disablePullRequestAutoMerge(input: { pullRequestId: $pr }) { pullRequest { id } } }"#;
const REPLY: &str = r#"
mutation($thread: ID!, $body: String!) {
  addPullRequestReviewThreadReply(input: { pullRequestReviewThreadId: $thread, body: $body }) { comment { id } }
}"#;
const SUGGESTED: &str = r#"
query($pr: ID!) { node(id: $pr) { ... on PullRequest { suggestedReviewers { reviewer { login name } } } } }"#;

/// Merges a PR. head makes GitHub refuse when someone pushed since the last check.
pub async fn merge_pr(host: &str, token: &str, pr_id: &str, method: &str, head: Option<&str>) -> Result<(), GhError> {
    graphql(host, token, MERGE, json!({ "pr": pr_id, "method": method, "head": head }), "action", true).await.map(|_| ())
}

/// Turns auto-merge on with a method, or off when method is None.
pub async fn set_auto_merge(host: &str, token: &str, pr_id: &str, method: Option<&str>) -> Result<(), GhError> {
    match method {
        Some(m) => graphql(host, token, ENABLE_AUTO_MERGE, json!({ "pr": pr_id, "method": m }), "action", true).await,
        None => graphql(host, token, DISABLE_AUTO_MERGE, json!({ "pr": pr_id }), "action", true).await,
    }
    .map(|_| ())
}

/// Replies to a review thread.
pub async fn reply_thread(host: &str, token: &str, thread_id: &str, body: &str) -> Result<(), GhError> {
    graphql(host, token, REPLY, json!({ "thread": thread_id, "body": body }), "action", true).await.map(|_| ())
}

/// People GitHub suggests as reviewers, from who changed the same files: (login, name).
pub async fn suggested_reviewers(host: &str, token: &str, pr_id: &str) -> Result<Vec<(String, String)>, GhError> {
    let data = graphql(host, token, SUGGESTED, json!({ "pr": pr_id }), "other", false).await?;
    Ok(data["node"]["suggestedReviewers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| Some((s["reviewer"]["login"].as_str()?.to_string(), s["reviewer"]["name"].as_str().unwrap_or("").to_string())))
        .collect())
}

/// Splits names into user logins and team slugs ("org/team" gives "team"), or None when a name
/// isn't valid or the list is empty or too long.
pub fn reviewer_lists(names: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    let valid = |s: &str| !s.is_empty() && s.len() <= 100 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let (mut users, mut teams) = (Vec::new(), Vec::new());
    for raw in names {
        let name = raw.trim().trim_start_matches('@');
        match name.split_once('/') {
            Some((org, team)) if valid(org) && valid(team) => teams.push(team.to_string()),
            None if valid(name) => users.push(name.to_string()),
            _ => return None,
        }
    }
    let total = users.len() + teams.len();
    (total > 0 && total <= 15).then_some((users, teams))
}

/// Asks people and teams to review, keeping the reviewers already requested.
pub async fn add_reviewers(host: &str, token: &str, repo: &str, number: i64, users: &[String], teams: &[String]) -> Result<(), GhError> {
    let body = json!({ "reviewers": users, "team_reviewers": teams });
    rest_send(host, token, reqwest::Method::POST, &format!("/repos/{repo}/pulls/{number}/requested_reviewers"), body).await.map(|_| ())
}

pub async fn resolve_thread(host: &str, token: &str, thread_id: &str) -> Result<(), GhError> {
    graphql(host, token, RESOLVE_THREAD, json!({ "id": thread_id }), "action", true).await.map(|_| ())
}

/// Changes the branch a PR merges into.
pub async fn retarget(host: &str, token: &str, pr_id: &str, base: &str) -> Result<(), GhError> {
    graphql(host, token, RETARGET, json!({ "pr": pr_id, "base": base }), "action", true).await.map(|_| ())
}

/// Merges the base branch into the PR's branch, as the Update branch button on GitHub does.
/// expected_head makes GitHub refuse when someone pushed since the last check.
pub async fn update_branch(host: &str, token: &str, repo: &str, number: i64, expected_head: Option<&str>) -> Result<(), GhError> {
    let body = match expected_head {
        Some(sha) => json!({ "expected_head_sha": sha }),
        None => json!({}),
    };
    rest_send(host, token, reqwest::Method::PUT, &format!("/repos/{repo}/pulls/{number}/update-branch"), body).await.map(|_| ())
}

/// Runs the failed jobs of a GitHub Actions workflow run again.
pub async fn rerun_failed(host: &str, token: &str, repo: &str, run_id: i64) -> Result<(), GhError> {
    rest_send(host, token, reqwest::Method::POST, &format!("/repos/{repo}/actions/runs/{run_id}/rerun-failed-jobs"), json!({})).await.map(|_| ())
}

// ---------- Behind the base branch ----------

/// A PR to compare with its base branch.
pub struct BehindQuery {
    pub id: String,
    pub repo: String,
    pub base: String,
    pub head: String,
}

/// How many commits each PR's branch is behind its base, in one request. Branches in forks
/// aren't supported and are left out by the caller.
pub async fn fetch_behind(host: &str, token: &str, list: &[BehindQuery]) -> Result<BTreeMap<String, i64>, GhError> {
    let mut out = BTreeMap::new();
    if list.is_empty() {
        return Ok(out);
    }
    let mut params = Vec::new();
    let mut fields = Vec::new();
    let mut vars = serde_json::Map::new();
    for (i, q) in list.iter().enumerate() {
        let Some((owner, name)) = q.repo.split_once('/') else { continue };
        params.push(format!("$o{i}: String!, $n{i}: String!, $b{i}: String!, $h{i}: String!"));
        fields.push(format!("p{i}: repository(owner: $o{i}, name: $n{i}) {{ ref(qualifiedName: $b{i}) {{ compare(headRef: $h{i}) {{ behindBy }} }} }}"));
        vars.insert(format!("o{i}"), json!(owner));
        vars.insert(format!("n{i}"), json!(name));
        vars.insert(format!("b{i}"), json!(format!("refs/heads/{}", q.base)));
        vars.insert(format!("h{i}"), json!(q.head));
    }
    let query = format!("query({}) {{ {} }}", params.join(", "), fields.join("\n"));
    let data = graphql(host, token, &query, Value::Object(vars), "check", false).await?;
    for (i, q) in list.iter().enumerate() {
        if let Some(n) = data[format!("p{i}")]["ref"]["compare"]["behindBy"].as_i64() {
            out.insert(q.id.clone(), n);
        }
    }
    Ok(out)
}

// ---------- Branch rules ----------

/// Combines the active rules for a branch. Several rulesets can apply; the strictest wins.
pub fn rules_from(list: &Value) -> BranchRules {
    let mut r = BranchRules::default();
    for rule in list.as_array().into_iter().flatten() {
        if rule["type"] != "pull_request" {
            continue;
        }
        let p = &rule["parameters"];
        r.required_approvals = r.required_approvals.max(p["required_approving_review_count"].as_i64().unwrap_or(0));
        r.code_owners |= p["require_code_owner_review"].as_bool().unwrap_or(false);
        r.threads_resolved |= p["required_review_thread_resolution"].as_bool().unwrap_or(false);
    }
    r
}

/// The rulesets that apply to a branch. Anyone who can read the repository can see them.
pub async fn fetch_rules(host: &str, token: &str, repo: &str, branch: &str) -> Result<BranchRules, GhError> {
    let branch: String = branch.chars().map(|c| if c.is_ascii_alphanumeric() || "-_./".contains(c) { c.to_string() } else { format!("%{:02X}", c as u32) }).collect();
    let (status, body) = rest(host, token, &format!("/repos/{repo}/rules/branches/{branch}"), "check", "application/vnd.github+json").await?;
    if status == 200 { Ok(rules_from(&body)) } else { Ok(BranchRules::default()) }
}

// ---------- Failed check details ----------

/// Strips terminal color codes and the timestamp GitHub puts at the start of each log line.
pub fn clean_log_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    let trimmed = out.trim_end_matches('\r');
    // "2026-11-18T15:04:05.1234567Z message"
    let bytes = trimmed.as_bytes();
    if bytes.len() > 20 && bytes[4] == b'-' && bytes[10] == b'T' {
        if let Some(space) = trimmed.find(' ') {
            if trimmed[..space].ends_with('Z') {
                return trimmed[space + 1..].to_string();
            }
        }
    }
    trimmed.to_string()
}

/// The part of a job log worth reading: the lines before and including the first error, or the
/// end of the log when no line is marked as an error. At most `max` lines.
pub fn log_excerpt(log: &str, max: usize) -> String {
    let lines: Vec<String> = log
        .lines()
        .map(clean_log_line)
        .filter(|l| !l.starts_with("##[group]") && !l.starts_with("##[endgroup]") && !l.trim().is_empty())
        .collect();
    let first_error = lines.iter().position(|l| l.contains("##[error]"));
    let (start, end) = match first_error {
        Some(i) => {
            let last_error = lines.iter().rposition(|l| l.contains("##[error]")).unwrap_or(i);
            let end = (last_error + 1).min(i + max);
            (end.saturating_sub(max), end)
        }
        None => (lines.len().saturating_sub(max), lines.len()),
    };
    lines[start..end].iter().map(|l| l.replace("##[error]", "Error: ")).collect::<Vec<_>>().join("\n")
}

/// A failed GitHub Actions job: the step that failed and the useful part of its log.
pub async fn job_details(host: &str, token: &str, repo: &str, job_id: i64) -> Result<Value, GhError> {
    let (status, job) = rest(host, token, &format!("/repos/{repo}/actions/jobs/{job_id}"), "other", "application/vnd.github+json").await?;
    if status != 200 {
        return Err(GhError::new(format!("GitHub could not find job {job_id} ({status}).")));
    }
    let step = job["steps"].as_array().into_iter().flatten().find(|s| s["conclusion"] == "failure").and_then(|s| s["name"].as_str()).map(str::to_string);
    let (log_status, log) = rest_text(host, token, &format!("/repos/{repo}/actions/jobs/{job_id}/logs"), "other", "application/vnd.github+json").await?;
    let excerpt = if log_status == 200 { log_excerpt(&log, 40) } else { String::new() };
    Ok(json!({
        "step": step,
        "excerpt": excerpt,
        "logAvailable": log_status == 200,
        "jobName": job["name"],
        "runAttempt": job["run_attempt"],
    }))
}

// ---------- Standup ----------

const STANDUP_QUERY: &str = r#"
query($merged: String!, $opened: String!, $reviewed: String!, $login: String!) {
  merged: search(query: $merged, type: ISSUE, first: 50) { nodes { ... on PullRequest { number title url mergedAt repository { nameWithOwner } } } }
  opened: search(query: $opened, type: ISSUE, first: 50) { nodes { ... on PullRequest { number title url createdAt isDraft repository { nameWithOwner } } } }
  reviewed: search(query: $reviewed, type: ISSUE, first: 50) { nodes { ... on PullRequest {
    number title url repository { nameWithOwner }
    reviews(author: $login, last: 20) { nodes { state submittedAt } }
  } } }
}"#;

/// Your merged, opened, and reviewed PRs since a date (YYYY-MM-DD), for the standup summary.
pub async fn standup(host: &str, token: &str, login: &str, since: &str) -> Result<Value, GhError> {
    graphql(host, token, STANDUP_QUERY, json!({
        "merged": format!("is:pr author:@me is:merged merged:>={since}"),
        "opened": format!("is:pr author:@me created:>={since}"),
        "reviewed": format!("is:pr reviewed-by:@me -author:@me updated:>={since}"),
        "login": login,
    }), "other", false).await
}

// ---------- Release tracker ----------

/// The latest releases and deployments of each repository, in one request.
pub async fn fetch_release_targets(host: &str, token: &str, repos: &[String]) -> Result<BTreeMap<String, Value>, GhError> {
    let mut out = BTreeMap::new();
    if repos.is_empty() {
        return Ok(out);
    }
    let mut params = Vec::new();
    let mut fields = Vec::new();
    let mut vars = serde_json::Map::new();
    for (i, repo) in repos.iter().enumerate() {
        let Some((owner, name)) = repo.split_once('/') else { continue };
        params.push(format!("$o{i}: String!, $n{i}: String!"));
        fields.push(format!(
            "r{i}: repository(owner: $o{i}, name: $n{i}) {{
  releases(first: 10, orderBy: {{ field: CREATED_AT, direction: DESC }}) {{ nodes {{ tagName isDraft publishedAt tagCommit {{ oid }} }} }}
  deployments(last: 20) {{ nodes {{ environment commitOid createdAt latestStatus {{ state }} }} }}
}}"
        ));
        vars.insert(format!("o{i}"), json!(owner));
        vars.insert(format!("n{i}"), json!(name));
    }
    let query = format!("query({}) {{ {} }}", params.join(", "), fields.join("\n"));
    let data = graphql(host, token, &query, Value::Object(vars), "check", false).await?;
    for (i, repo) in repos.iter().enumerate() {
        out.insert(repo.clone(), data[format!("r{i}")].clone());
    }
    Ok(out)
}

/// Whether `target` contains `commit`: the comparison from commit to target is ahead or equal.
pub async fn contains_commit(host: &str, token: &str, repo: &str, commit: &str, target: &str) -> Result<bool, GhError> {
    let (status, body) = rest(host, token, &format!("/repos/{repo}/compare/{commit}...{target}?per_page=1"), "check", "application/vnd.github+json").await?;
    Ok(status == 200 && matches!(body["status"].as_str(), Some("ahead" | "identical")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light_node(updated: &str, counts: Value) -> Value {
        json!({
            "id": "PR_1", "updatedAt": updated, "mergeable": "MERGEABLE", "mergeStateStatus": "BLOCKED",
            "reviewDecision": "REVIEW_REQUIRED", "isDraft": false,
            "commits": { "nodes": [{ "commit": { "oid": "abc", "statusCheckRollup": { "state": "PENDING", "counts": counts } } }] }
        })
    }

    #[test]
    fn fingerprint_changes_when_a_check_finishes() {
        let pending = json!({ "checkRunCountsByState": [{ "state": "SUCCESS", "count": 1 }, { "state": "IN_PROGRESS", "count": 1 }, { "state": "FAILURE", "count": 0 }] });
        let finished = json!({ "checkRunCountsByState": [{ "state": "SUCCESS", "count": 2 }, { "state": "IN_PROGRESS", "count": 0 }] });
        let a = fingerprint(&light_node("2026-12-01T10:00:00Z", pending.clone()));
        // Zero counts don't matter, so a light node and a full node with more states match.
        assert_eq!(a, fingerprint(&light_node("2026-12-01T10:00:00Z", json!({ "checkRunCountsByState": [{ "state": "IN_PROGRESS", "count": 1 }, { "state": "SUCCESS", "count": 1 }] }))));
        assert!(a.ends_with("IN_PROGRESS=1,SUCCESS=1"));
        assert_ne!(a, fingerprint(&light_node("2026-12-01T10:00:00Z", finished)));
        assert_ne!(a, fingerprint(&light_node("2026-12-01T10:05:00Z", pending)));
        // A PR without checks still has a fingerprint.
        assert!(fingerprint(&json!({ "id": "PR_2", "updatedAt": "x" })).starts_with("x|"));
    }

    #[test]
    fn build_pr_list_keeps_the_first_list_for_each_pr() {
        let node = |id: &str, title: &str| json!({ "id": id, "number": 1, "title": title, "author": { "login": "ana", "name": "Ana" } });
        let found = PrNodes {
            viewer: "me".into(),
            viewer_name: "Me".into(),
            rate_limit: None,
            nodes: vec![
                ("author".into(), node("A", "Mine")),
                ("review-requested".into(), node("B", "Asked")),
                ("reviewed".into(), node("B", "Asked")),
                ("reviewed".into(), node("C", "Reviewed")),
            ],
        };
        let list = build_pr_list(found);
        let got: Vec<(&str, &str)> = list.prs.iter().map(|p| (p.id.as_str(), p.relation.as_str())).collect();
        assert_eq!(got, vec![("A", "author"), ("B", "review-requested"), ("C", "reviewed")]);
        assert_eq!(list.people.get("me").map(String::as_str), Some("Me"));
        assert_eq!(list.people.get("ana").map(String::as_str), Some("Ana"));
    }

    #[test]
    fn light_and_full_queries_ask_for_the_same_check_counts() {
        assert!(light_query().contains(COUNTS));
        assert!(pr_query().contains(COUNTS));
        assert!(!light_query().contains("comments"));
    }

    #[test]
    fn host_handling() {
        assert_eq!(normalize_host("https://github.example.edu/"), "github.example.edu");
        assert_eq!(normalize_host(""), "github.com");
        assert_eq!(graphql_endpoint("github.com"), "https://api.github.com/graphql");
        assert_eq!(graphql_endpoint("github.example.edu"), "https://github.example.edu/api/graphql");
        assert_eq!(web_origin("https://github.com"), "https://github.com");
        assert_eq!(rest_base("github.example.edu"), "https://github.example.edu/api/v3");
    }

    #[test]
    fn failed_checks_keep_failures_only() {
        let rollup = json!({ "contexts": { "nodes": [
            { "__typename": "CheckRun", "name": "build", "conclusion": "FAILURE", "detailsUrl": "https://gh/x/1" },
            { "__typename": "CheckRun", "name": "build", "conclusion": "FAILURE", "detailsUrl": "https://gh/x/1" },
            { "__typename": "CheckRun", "name": "lint", "conclusion": "SUCCESS" },
            { "__typename": "StatusContext", "context": "ci/jenkins", "state": "ERROR", "targetUrl": "https://ci/3" }
        ] } });
        let names: Vec<String> = failed_checks(&rollup).into_iter().map(|c| c.name).collect();
        assert_eq!(names, vec!["build", "ci/jenkins"]);
        assert!(failed_checks(&Value::Null).is_empty());
    }

    #[test]
    fn actions_links_give_run_and_job() {
        assert_eq!(actions_ids("https://gh/o/r/actions/runs/1333444/job/2884858"), (Some(1333444), Some(2884858)));
        assert_eq!(actions_ids("https://gh/o/r/actions/runs/12/jobs/34?pr=1"), (Some(12), Some(34)));
        assert_eq!(actions_ids("https://ci.example.edu/job/build/7"), (None, None));
    }

    #[test]
    fn checks_keep_order_and_last_state() {
        let rollup = json!({ "contexts": { "nodes": [
            { "__typename": "CheckRun", "name": "build", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://gh/1" },
            { "__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "SKIPPED" },
            { "__typename": "CheckRun", "name": "test", "status": "IN_PROGRESS" },
            { "__typename": "StatusContext", "context": "ci/jenkins", "state": "SUCCESS", "targetUrl": "https://ci/2" },
            { "__typename": "CheckRun", "name": "build", "status": "COMPLETED", "conclusion": "SUCCESS", "detailsUrl": "https://gh/3" }
        ] } });
        let got: Vec<(String, String)> = checks(&rollup).into_iter().map(|c| (c.name, c.state)).collect();
        let want = [("build", "SUCCESS"), ("lint", "SKIPPED"), ("test", "PENDING"), ("ci/jenkins", "SUCCESS")];
        assert_eq!(got, want.map(|(a, b)| (a.to_string(), b.to_string())));
        assert_eq!(checks(&rollup)[0].url.as_deref(), Some("https://gh/3"));
        assert!(checks(&Value::Null).is_empty());
    }

    #[test]
    fn check_states_normalize() {
        let rollup = json!({ "contexts": { "nodes": [
            { "__typename": "CheckRun", "name": "build", "status": "COMPLETED", "conclusion": "FAILURE" },
            { "__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "SKIPPED" },
            { "__typename": "CheckRun", "name": "test", "status": "IN_PROGRESS" },
            { "__typename": "StatusContext", "context": "ci/jenkins", "state": "ERROR" }
        ] } });
        let s = check_states(&rollup);
        assert_eq!(s["build"], "FAILURE");
        assert_eq!(s["lint"], "SUCCESS");
        assert_eq!(s["test"], "PENDING");
        assert_eq!(s["ci/jenkins"], "FAILURE");
    }

    #[test]
    fn threads_keep_unresolved_only() {
        let node = json!({ "reviewThreads": { "nodes": [
            { "id": "T1", "isResolved": false, "path": "src/a.rs", "line": 12, "viewerCanResolve": true,
              "comments": { "totalCount": 3, "nodes": [
                { "bodyText": "Please rename\n\n\n\nthis  ", "createdAt": "2026-11-17T10:00:00Z", "url": "u", "author": { "login": "rh" }, "pullRequestReview": { "id": "R1" } },
                { "bodyText": "Done", "createdAt": "2026-11-17T11:00:00Z", "author": { "login": "me" } }
              ] },
              "latest": { "nodes": [{ "createdAt": "2026-11-17T12:00:00Z", "author": { "login": "me" } }] } },
            { "id": "T2", "isResolved": true }
        ] } });
        let t = open_threads(&node);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].body, "Please rename\n\nthis");
        assert_eq!(t[0].comments.len(), 2);
        assert_eq!(t[0].comments[0].review_id.as_deref(), Some("R1"));
        assert_eq!((t[0].comments[1].author.as_str(), t[0].comments[1].body.as_str()), ("me", "Done"));
        assert_eq!((t[0].replies, t[0].last_author.as_str(), t[0].line), (2, "me", Some(12)));
        assert_eq!(shorten("abcdef", 3), "abc…");
    }

    #[test]
    fn clip_keeps_lines_and_cuts_long_text() {
        assert_eq!(clip("  a  \n\n\n b\n", 100), "a\n\n b");
        assert_eq!(clip("abcdef", 3), "abc…");
        assert_eq!(clip("ab cdef", 3), "ab…");
        assert_eq!(clip("", 3), "");
    }

    #[test]
    fn rules_take_the_strictest() {
        let list = json!([
            { "type": "deletion", "parameters": null },
            { "type": "pull_request", "parameters": { "required_approving_review_count": 1, "required_review_thread_resolution": true, "require_code_owner_review": false } },
            { "type": "pull_request", "parameters": { "required_approving_review_count": 2, "require_code_owner_review": true } }
        ]);
        assert_eq!(rules_from(&list), BranchRules { required_approvals: 2, code_owners: true, threads_resolved: true });
        assert_eq!(rules_from(&Value::Null), BranchRules::default());
    }

    #[test]
    fn log_excerpt_finds_the_error() {
        let log = "2026-11-18T15:04:05.1234567Z ##[group]Run make\n2026-11-18T15:04:05.2Z \u{1b}[31mcompiling\u{1b}[0m\n2026-11-18T15:04:06.0Z ##[error]Process completed with exit code 2.\n2026-11-18T15:04:07.0Z Post job cleanup.";
        assert_eq!(log_excerpt(log, 40), "compiling\nError: Process completed with exit code 2.");
        assert_eq!(log_excerpt("a\nb\nc", 2), "b\nc");
    }

    #[test]
    fn request_times_keep_the_latest() {
        let node = json!({ "timelineItems": { "nodes": [
            { "createdAt": "2026-11-16T10:00:00Z", "actor": { "login": "amy" }, "requestedReviewer": { "login": "rh" } },
            { "createdAt": "2026-11-17T10:00:00Z", "actor": { "login": "bc" }, "requestedReviewer": { "login": "rh" } },
            { "createdAt": "2026-11-15T10:00:00Z", "requestedReviewer": { "teamName": "core" } },
            {}
        ] } });
        let (t, by) = request_times(&node);
        assert_eq!(t["rh"], "2026-11-17T10:00:00Z");
        assert_eq!(t["core"], "2026-11-15T10:00:00Z");
        assert_eq!(by.get("rh").map(String::as_str), Some("bc"));
        assert_eq!(by.get("core"), None);
    }

    #[test]
    fn merge_settings_come_from_the_repository() {
        let repo = json!({ "mergeCommitAllowed": false, "squashMergeAllowed": true, "rebaseMergeAllowed": true });
        assert_eq!(merge_methods(&repo), vec!["SQUASH", "REBASE"]);
        assert!(merge_methods(&Value::Null).is_empty());
        let node = json!({
            "id": "P1", "repository": { "nameWithOwner": "o/r", "squashMergeAllowed": true, "viewerDefaultMergeMethod": "SQUASH", "autoMergeAllowed": true },
            "autoMergeRequest": { "mergeMethod": "SQUASH", "enabledBy": { "login": "me" } },
            "viewerCanDisableAutoMerge": true
        });
        let pr = normalize_pr(&node, "author");
        assert_eq!(pr.default_merge_method.as_deref(), Some("SQUASH"));
        assert!(pr.auto_merge_allowed && pr.viewer_can_disable_auto_merge && !pr.viewer_can_enable_auto_merge);
        assert_eq!(pr.auto_merge, Some(AutoMerge { method: "SQUASH".into(), enabled_by: "me".into() }));
        assert_eq!(normalize_pr(&json!({ "autoMergeRequest": null }), "author").auto_merge, None);
    }

    #[test]
    fn reviewer_names_are_checked() {
        assert_eq!(reviewer_lists(&["amy".into(), "o/core-team".into(), "@bc".into()]), Some((vec!["amy".into(), "bc".into()], vec!["core-team".into()])));
        assert_eq!(reviewer_lists(&["bad name".into()]), None);
        assert_eq!(reviewer_lists(&[]), None);
    }
}
