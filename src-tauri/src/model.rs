//! Data shapes shared by the poller and the window. Field names match the JavaScript window
//! code, so they serialize in camelCase.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Comment {
    pub id: String,
    pub author: String,
    pub created_at: String,
    pub url: Option<String>,
    /// The comment as plain text, without Markdown, clipped to a few thousand characters.
    pub body: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Review {
    pub id: String,
    pub state: String,
    pub author: String,
    pub submitted_at: Option<String>,
    pub url: Option<String>,
    pub comment_count: i64,
    /// The commit the review was left on, for "changes since my review".
    pub commit_oid: Option<String>,
    /// The review's summary as plain text. Empty when the reviewer left only inline comments.
    pub body: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FailedCheck {
    pub name: String,
    pub url: Option<String>,
    /// For GitHub Actions: the workflow run and job, from the check's link.
    pub run_id: Option<i64>,
    pub job_id: Option<i64>,
    /// How many times this check failed and then passed on the same commit, in the last 30 days.
    pub flaky: i64,
}

/// One comment in a review thread.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ThreadComment {
    pub author: String,
    pub body: String,
    pub created_at: String,
    pub url: Option<String>,
    /// The review the comment belongs to, so activity can quote a reply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_id: Option<String>,
}

/// An unresolved review thread on your PR.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Thread {
    pub id: String,
    pub path: String,
    pub line: Option<i64>,
    pub author: String,
    /// The first comment as plain text.
    pub body: String,
    pub url: Option<String>,
    pub created_at: String,
    /// Who wrote the latest comment, and when.
    pub last_author: String,
    pub last_at: String,
    pub replies: i64,
    pub outdated: bool,
    pub viewer_can_resolve: bool,
    /// Every comment, oldest first, up to the first 50.
    pub comments: Vec<ThreadComment>,
}

/// Branch rules for a PR's base branch, from the repository's rulesets.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct BranchRules {
    pub required_approvals: i64,
    pub code_owners: bool,
    pub threads_resolved: bool,
}

/// Who a PR waits on. kind: you, reviewers, ci, conflict, draft, merge, or none.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Blocked {
    pub kind: String,
    pub who: Vec<String>,
    pub reason: String,
}

/// One check on the latest commit. state: SUCCESS, FAILURE, PENDING, or SKIPPED (skipped,
/// neutral, or stale).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Check {
    pub name: String,
    pub state: String,
    pub url: Option<String>,
}

/// Auto-merge that's turned on for a PR: how it merges and who turned it on.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoMerge {
    /// MERGE, SQUASH, or REBASE.
    pub method: String,
    pub enabled_by: String,
}

/// A reviewer to ask again after a push: login and GraphQL node ID.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ReReview {
    pub login: String,
    pub id: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pr {
    pub id: String,
    pub number: i64,
    pub title: String,
    pub url: String,
    pub is_draft: bool,
    pub repo: String,
    pub author: String,
    pub created_at: String,
    pub updated_at: String,
    pub review_decision: Option<String>,
    pub ci_state: Option<String>,
    pub last_commit_at: Option<String>,
    pub head_oid: Option<String>,
    /// Branch names: the PR's branch and the branch it merges into.
    pub head_ref: String,
    pub base_ref: String,
    /// The latest commit's first line and author (GitHub login, or the commit's author name).
    pub last_commit_message: String,
    pub last_commit_author: String,
    /// MERGEABLE, CONFLICTING, or UNKNOWN.
    pub mergeable: String,
    /// GitHub's merge state: BEHIND, BLOCKED, CLEAN, DIRTY, DRAFT, UNSTABLE, and others.
    pub merge_state: String,
    /// Commits on the base branch that this branch doesn't have yet. None when unknown.
    pub behind_by: Option<i64>,
    /// The head branch is in a fork.
    pub cross_repo: bool,
    pub labels: Vec<String>,
    /// Requested reviewers asked as code owners.
    pub code_owners: Vec<String>,
    pub threads: Vec<Thread>,
    pub rules: Option<BranchRules>,
    /// Check name to state on the latest commit: SUCCESS, FAILURE, or PENDING. Kept in the engine.
    #[serde(skip)]
    pub check_states: BTreeMap<String, String>,
    /// Every check on the latest commit, in GitHub's order, for the dots under the title.
    pub checks: Vec<Check>,
    pub additions: i64,
    pub deletions: i64,
    pub changed_files: i64,
    pub comment_count: i64,
    pub comments: Vec<Comment>,
    pub reviews: Vec<Review>,
    pub requested_reviewers: Vec<String>,
    /// When each reviewer or team was last asked, keyed by login or team name.
    pub requested_at: BTreeMap<String, String>,
    /// Who last asked each reviewer or team, keyed by login or team name.
    pub requested_by: BTreeMap<String, String>,
    /// Merge methods the repository allows, in GitHub's order: MERGE, SQUASH, REBASE.
    pub merge_methods: Vec<String>,
    /// The method you used last in this repository, when GitHub knows it.
    pub default_merge_method: Option<String>,
    pub auto_merge_allowed: bool,
    pub auto_merge: Option<AutoMerge>,
    pub viewer_can_enable_auto_merge: bool,
    pub viewer_can_disable_auto_merge: bool,
    pub failed_checks: Vec<FailedCheck>,
    /// Login to GraphQL node ID, for asking reviewers again.
    pub user_ids: BTreeMap<String, String>,
    pub viewer_can_update: bool,
    /// Login to profile name.
    pub people: BTreeMap<String, String>,
    /// "author", "review-requested", or "reviewed" (someone else's PR you reviewed, until it
    /// merges or closes).
    pub relation: String,
    /// On someone else's PR: your latest review. APPROVED or CHANGES_REQUESTED, or COMMENTED
    /// when you only commented. Added by status::annotate.
    pub viewer_review: Option<String>,
    // Added by status::annotate.
    pub your_turn: bool,
    pub your_turn_since: Option<String>,
    pub last_activity_at: Option<String>,
    pub stale: bool,
    pub ready_to_merge: bool,
    pub re_review: Vec<ReReview>,
    /// Current approvals, one per reviewer.
    pub approvals: i64,
    pub blocked: Option<Blocked>,
    /// On a PR you review: a link to the changes since your last review.
    pub since_review_url: Option<String>,
}

/// Something new on a PR. Events from one person on one PR group into one, with counts by kind.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: String,
    pub pr_id: String,
    pub repo: String,
    pub number: Option<i64>,
    pub title: String,
    pub actor: Option<String>,
    pub url: Option<String>,
    pub at: String,
    pub counts: BTreeMap<String, i64>,
    /// Comment and review IDs, so the same item is never counted twice.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    /// When each decision happened, so a later approval replaces an earlier change request.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub decision_at: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The start of the latest comment's text, for Activity and notifications.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held_since: Option<i64>,
}

impl Event {
    /// Counts by kind. Events without counts count once as their own kind.
    pub fn counts_or_default(&self) -> BTreeMap<String, i64> {
        if self.counts.is_empty() {
            BTreeMap::from([(self.kind.clone(), 1)])
        } else {
            self.counts.clone()
        }
    }
}

/// A merged PR, for the Merged list in the side panel.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct MergedPr {
    pub id: String,
    pub repo: String,
    pub number: i64,
    pub title: String,
    pub url: String,
    pub merged_at: String,
    pub merged_by: Option<String>,
    pub head_ref: String,
    pub base_ref: String,
    pub merge_commit: Option<String>,
    /// The first release tag that contains the merge, when the release tracker found one.
    pub released_in: Option<String>,
    /// Deployment environments whose latest successful deployment contains the merge.
    pub deployed_to: Vec<String>,
}

/// What the app already saw on a PR, to tell new activity from old.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Snapshot {
    pub title: String,
    pub url: String,
    pub repo: String,
    pub number: i64,
    pub comments: Vec<String>,
    pub reviews: Vec<String>,
    pub head_oid: Option<String>,
    pub ci_state: Option<String>,
    pub conflict: bool,
    pub stale: bool,
    /// None in snapshots saved before these fields existed, so an upgrade doesn't notify about
    /// every PR at once.
    pub relation: Option<String>,
    pub ready: Option<bool>,
}
