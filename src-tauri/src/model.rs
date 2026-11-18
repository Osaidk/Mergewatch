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
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FailedCheck {
    pub name: String,
    pub url: Option<String>,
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
    pub additions: i64,
    pub deletions: i64,
    pub changed_files: i64,
    pub comment_count: i64,
    pub comments: Vec<Comment>,
    pub reviews: Vec<Review>,
    pub requested_reviewers: Vec<String>,
    /// When each reviewer or team was last asked, keyed by login or team name.
    pub requested_at: BTreeMap<String, String>,
    pub failed_checks: Vec<FailedCheck>,
    /// Login to GraphQL node ID, for asking reviewers again.
    pub user_ids: BTreeMap<String, String>,
    pub viewer_can_update: bool,
    /// Login to profile name.
    pub people: BTreeMap<String, String>,
    /// "author" or "review-requested".
    pub relation: String,
    // Added by status::annotate.
    pub your_turn: bool,
    pub your_turn_since: Option<String>,
    pub last_activity_at: Option<String>,
    pub stale: bool,
    pub ready_to_merge: bool,
    pub re_review: Vec<ReReview>,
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
}
