//! A PR's CI and reviews: the CI line (`Review::of`, GitHub's answer as plain facts, is in facts.rs). Pure.
use std::collections::BTreeSet;

use serde_json::Value;

use crate::facts::{text, Check, GhPr, Run};

/// The GraphQL query the facts ask for one PR.
pub const PR_QUERY: &str = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){
pullRequest(number:$number){author{login} reviewDecision
latestOpinionatedReviews(first:30){nodes{state author{login}}}
reviewThreads(first:100){nodes{id isResolved path line originalLine comments(last:1){nodes{id url body isMinimized author{login __typename}}}}}
comments(last:50){nodes{id url createdAt body isMinimized author{login __typename}}}
reviews(last:30){nodes{id url state body submittedAt author{login __typename}}}
commits(last:1){nodes{commit{oid statusCheckRollup{contexts(first:100){nodes{__typename
... on CheckRun{name status conclusion detailsUrl isRequired(pullRequestNumber:$number)}
... on StatusContext{context state description targetUrl isRequired(pullRequestNumber:$number)}}}}}}}}}}";

/// One entry of GraphQL's check rollup as a check: the bucket as `gh pr checks` names it.
pub(crate) fn check_of(c: &Value) -> Check {
    if c["__typename"] == "StatusContext" {
        let bucket = match c["state"].as_str() {
            Some("SUCCESS") => "pass",
            Some("PENDING" | "EXPECTED") => "pending",
            _ => "fail",
        };
        return Check {
            name: text(c, "context"),
            bucket: bucket.into(),
            required: c["isRequired"].as_bool() == Some(true),
            url: text(c, "targetUrl"),
            note: text(c, "description"),
        };
    }
    let bucket = if c["status"] != "COMPLETED" {
        "pending"
    } else {
        match c["conclusion"].as_str().unwrap_or_default() {
            "SKIPPED" => "skipping",
            "SUCCESS" | "NEUTRAL" => "pass",
            "CANCELLED" | "STALE" => "cancel",
            _ => "fail",
        }
    };
    Check {
        name: text(c, "name"),
        bucket: bucket.into(),
        required: c["isRequired"].as_bool() == Some(true),
        url: text(c, "detailsUrl"),
        note: String::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CiState {
    Failed,
    Running,
    Passed,
}

impl CiState {
    pub fn word(self) -> &'static str {
        match self {
            CiState::Failed => "failed",
            CiState::Running => "running",
            CiState::Passed => "passed",
        }
    }
}

/// What each of gh's check buckets counts as.
const BUCKET_STATES: [(&str, CiState); 4] = [
    ("pass", CiState::Passed),
    ("skipping", CiState::Passed),
    ("pending", CiState::Running),
    ("fail", CiState::Failed),
];

/// The conclusions of a finished workflow run that count as passed.
const PASSING_CONCLUSIONS: [&str; 3] = ["success", "skipped", "neutral"];

fn bucket_state(bucket: &str) -> Option<CiState> {
    BUCKET_STATES
        .iter()
        .find(|(b, _)| *b == bucket)
        .map(|(_, s)| *s)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ci {
    pub state: CiState,
    pub text: String,
    pub failed: Vec<String>,
    pub optional: usize,
}

impl Ci {
    /// The PR's required checks (every check when none is required) plus workflow runs started by hand on its head:
    /// counts, the failed names, the run id. A check that is not required and failed is counted apart.
    pub fn summary(checks: &[Check], runs: &[Run], pr: Option<&GhPr>) -> Option<Ci> {
        let (mut passed, mut running, mut failed) = (0, 0, 0);
        let mut failed_names: Vec<String> = Vec::new();
        let required: Vec<&Check> = checks.iter().filter(|c| c.required).collect();
        let optional_failed = checks
            .iter()
            .filter(|c| !required.is_empty() && !c.required && c.bucket == "fail")
            .count();
        let counted: Vec<&Check> = if required.is_empty() {
            checks.iter().collect()
        } else {
            required
        };
        for c in counted {
            // 'cancel' is a check a newer push replaced, not a failure: it has no state
            match bucket_state(&c.bucket) {
                Some(CiState::Passed) => passed += 1,
                Some(CiState::Running) => running += 1,
                Some(CiState::Failed) => {
                    failed += 1;
                    failed_names.push(c.name.clone());
                }
                None => {}
            }
        }
        let mut run_id: Option<u64> = None;
        let head = pr.map_or("", |p| p.head_oid.as_str());
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for r in runs {
            if r.event != "workflow_dispatch"
                || (!head.is_empty() && r.head_sha != head)
                || !seen.insert(&r.workflow)
            {
                continue;
            }
            run_id = run_id.filter(|id| *id != 0).or(r.id);
            if r.status != "completed" {
                running += 1;
            } else if PASSING_CONCLUSIONS.contains(&&*r.conclusion) {
                passed += 1;
            } else if r.conclusion != "cancelled" {
                failed += 1;
                failed_names.push(r.workflow.clone());
            }
        }
        if passed + running + failed + optional_failed == 0 {
            return None;
        }
        let mut words = [(passed, "passed"), (running, "running"), (failed, "failed")]
            .iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, what)| format!("{n} {what}"))
            .collect::<Vec<_>>()
            .join(", ");
        if !failed_names.is_empty() {
            words += &format!(" ({})", failed_names.join(", "));
        }
        if optional_failed > 0 {
            let noun = if optional_failed == 1 {
                "check"
            } else {
                "checks"
            };
            words += &format!(" · {optional_failed} optional {noun} failed");
        }
        let state = if failed > 0 {
            CiState::Failed
        } else if running > 0 {
            CiState::Running
        } else {
            CiState::Passed
        };
        let head = run_id
            .filter(|id| *id != 0)
            .map_or("CI: ".to_string(), |id| format!("CI {id}: "));
        Some(Ci {
            state,
            text: head + &words,
            failed: failed_names,
            optional: optional_failed,
        })
    }
}

#[cfg(test)]
#[path = "tests/ci.rs"]
mod tests;
