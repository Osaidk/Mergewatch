//! GitHub API access for github.com and GitHub Enterprise Server. The PR list uses one GraphQL
//! request per check. Every request that reaches GitHub is counted by purpose.

use crate::model::{Comment, FailedCheck, MergedPr, Pr, Review};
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
    Ok(res)
}

/// Runs a GraphQL request and returns its data. With strict, any error fails, as changes must.
pub async fn graphql(host: &str, token: &str, query: &str, variables: Value, purpose: &str, strict: bool) -> Result<Value, GhError> {
    let url = graphql_endpoint(host);
    let req = CLIENT.post(&url).bearer_auth(token).json(&json!({ "query": query, "variables": variables }));
    let res = send(req, &url, purpose).await?;
    match res.status().as_u16() {
        401 => return Err(GhError::new("GitHub rejected the token (401). Check the token or sign in again.")),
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

/// GET on a REST path. Returns the status and body; 202 means GitHub is still computing.
pub async fn rest(host: &str, token: &str, path: &str, purpose: &str, accept: &str) -> Result<(u16, Value), GhError> {
    let url = format!("{}{}", rest_base(host), path);
    let req = CLIENT.get(&url).bearer_auth(token).header("Accept", accept);
    let res = send(req, &url, purpose).await?;
    match res.status().as_u16() {
        401 => Err(GhError::new("GitHub rejected the token (401). Check the token or sign in again.")),
        403 | 429 => Err(rate_limit_error(&res, "REST")),
        status => {
            let text = res.text().await.unwrap_or_default();
            Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
        }
    }
}

const USER: &str = "login ... on User { id name }";

fn pr_fields() -> String {
    format!(
        r#"
  ... on PullRequest {{
    id number title url isDraft state createdAt updatedAt reviewDecision mergeable viewerCanUpdate
    additions deletions changedFiles headRefName baseRefName
    repository {{ nameWithOwner }}
    author {{ {USER} }}
    comments(last: 30) {{ totalCount nodes {{ id createdAt url author {{ {USER} }} }} }}
    reviews(last: 30) {{ totalCount nodes {{ id state submittedAt url author {{ {USER} }} comments {{ totalCount }} }} }}
    reviewRequests(first: 10) {{ nodes {{ requestedReviewer {{ ... on User {{ id login name }} ... on Team {{ teamName: name }} }} }} }}
    timelineItems(itemTypes: [REVIEW_REQUESTED_EVENT], last: 20) {{ nodes {{ ... on ReviewRequestedEvent {{
      createdAt requestedReviewer {{ ... on User {{ login }} ... on Team {{ teamName: name }} }}
    }} }} }}
    commits(last: 1) {{ nodes {{ commit {{ oid committedDate messageHeadline author {{ name user {{ login }} }} statusCheckRollup {{ state contexts(first: 30) {{ nodes {{
      __typename
      ... on CheckRun {{ name conclusion status detailsUrl }}
      ... on StatusContext {{ context state targetUrl }}
    }} }} }} }} }} }}
  }}"#
    )
}

fn pr_query() -> String {
    let fields = pr_fields();
    format!(
        r#"
query($mine: String!, $review: String!, $withReview: Boolean!) {{
  viewer {{ login name }}
  rateLimit {{ cost remaining limit resetAt }}
  mine: search(query: $mine, type: ISSUE, first: 50) {{ nodes {{ {fields} }} }}
  review: search(query: $review, type: ISSUE, first: 50) @include(if: $withReview) {{ nodes {{ {fields} }} }}
}}"#
    )
}

const STATE_QUERY: &str = r#"
query($ids: [ID!]!) {
  nodes(ids: $ids) { ... on PullRequest {
    id number title url state merged mergedAt headRefName baseRefName repository { nameWithOwner }
    mergedBy { login ... on User { name } }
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
        let check = FailedCheck { name, url };
        if !out.contains(&check) {
            out.push(check);
        }
    }
    out
}

/// When each reviewer or team was last asked to review.
pub fn request_times(node: &Value) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for e in node["timelineItems"]["nodes"].as_array().into_iter().flatten() {
        let who = e["requestedReviewer"]["login"].as_str().or(e["requestedReviewer"]["teamName"].as_str());
        if let (Some(who), Some(at)) = (who, e["createdAt"].as_str()) {
            if out.get(who).is_none_or(|prev| at > prev.as_str()) {
                out.insert(who.to_string(), at.to_string());
            }
        }
    }
    out
}

pub fn normalize_pr(node: &Value, relation: &str) -> Pr {
    let mut people = BTreeMap::new();
    let mut user_ids = BTreeMap::new();
    collect_people(&mut people, &node["author"]);
    let comments: Vec<Comment> = node["comments"]["nodes"].as_array().into_iter().flatten().map(|c| {
        collect_people(&mut people, &c["author"]);
        Comment { id: s(&c["id"]), author: c["author"]["login"].as_str().unwrap_or("ghost").into(), created_at: s(&c["createdAt"]), url: opt(&c["url"]) }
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
        }
    }).collect();
    let mut requested = Vec::new();
    for n in node["reviewRequests"]["nodes"].as_array().into_iter().flatten() {
        let who = &n["requestedReviewer"];
        collect_people(&mut people, who);
        collect_ids(&mut user_ids, who);
        if let Some(name) = who["login"].as_str().or(who["teamName"].as_str()) {
            requested.push(name.to_string());
        }
    }
    let commit = &node["commits"]["nodes"][0]["commit"];
    let rollup = &commit["statusCheckRollup"];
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
        additions: node["additions"].as_i64().unwrap_or(0),
        deletions: node["deletions"].as_i64().unwrap_or(0),
        changed_files: node["changedFiles"].as_i64().unwrap_or(0),
        comment_count: node["comments"]["totalCount"].as_i64().unwrap_or(0),
        comments,
        reviews,
        requested_reviewers: requested,
        requested_at: request_times(node),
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

/// Your open PRs, plus PRs that request your review when that setting is on.
pub async fn fetch_pull_requests(host: &str, token: &str, include_review_requests: bool, purpose: &str) -> Result<PrList, GhError> {
    let data = graphql(host, token, &pr_query(), json!({
        "mine": "is:pr is:open author:@me archived:false sort:updated-desc",
        "review": "is:pr is:open review-requested:@me archived:false sort:updated-desc",
        "withReview": include_review_requests,
    }), purpose, false).await?;
    let mut prs: Vec<Pr> = Vec::new();
    for (list, relation) in [("mine", "author"), ("review", "review-requested")] {
        for n in data[list]["nodes"].as_array().into_iter().flatten() {
            if n["id"].as_str().is_some_and(|id| !prs.iter().any(|p| p.id == id)) {
                prs.push(normalize_pr(n, relation));
            }
        }
    }
    let mut people = BTreeMap::new();
    let viewer = s(&data["viewer"]["login"]);
    let viewer_name = s(&data["viewer"]["name"]);
    if !viewer_name.is_empty() {
        people.insert(viewer.clone(), viewer_name.clone());
    }
    for p in &prs {
        people.extend(p.people.clone());
    }
    let rate_limit = (!data["rateLimit"].is_null()).then(|| data["rateLimit"].clone());
    Ok(PrList { viewer, viewer_name, rate_limit, prs, people })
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
    })
}

const MERGED_QUERY: &str = r#"
query($q: String!) {
  search(query: $q, type: ISSUE, first: 100) {
    nodes { ... on PullRequest {
      id number title url mergedAt headRefName baseRefName repository { nameWithOwner }
      mergedBy { login ... on User { name } }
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn request_times_keep_the_latest() {
        let node = json!({ "timelineItems": { "nodes": [
            { "createdAt": "2026-11-16T10:00:00Z", "requestedReviewer": { "login": "rh" } },
            { "createdAt": "2026-11-17T10:00:00Z", "requestedReviewer": { "login": "rh" } },
            { "createdAt": "2026-11-15T10:00:00Z", "requestedReviewer": { "teamName": "core" } },
            {}
        ] } });
        let t = request_times(&node);
        assert_eq!(t["rh"], "2026-11-17T10:00:00Z");
        assert_eq!(t["core"], "2026-11-15T10:00:00Z");
    }
}
