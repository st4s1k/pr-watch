//! A PR's CI and reviews: GitHub's answer as plain facts, the CI line, and the word a PR gets, worst first. Pure.
use std::collections::BTreeSet;

use serde_json::Value;

use crate::facts::{nodes, text, Check, GhPr, Review, Run};
use crate::model::Tone;
use crate::says::pr_says;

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
fn check_of(c: &Value) -> Check {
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

impl Review {
    /// GraphQL's pullRequest as plain facts: the head the checks ran on, the checks, the review decision, approvals,
    /// change requests, unresolved threads, and of those the comments to answer (unresolved, last word not the
    /// author's). No pull request in the answer: the default review.
    pub fn of(raw: &Value) -> Review {
        let p = &raw["data"]["repository"]["pullRequest"];
        if p.as_object().is_none_or(|o| o.is_empty()) {
            return Review::default();
        }
        let me = p["author"]["login"].as_str().unwrap_or_default();
        let commit = nodes(&p["commits"])
            .last()
            .map_or(Value::Null, |c| c["commit"].clone());
        let contexts = &commit["statusCheckRollup"]["contexts"];
        let reviews = nodes(&p["latestOpinionatedReviews"]);
        let threads: Vec<&Value> = nodes(&p["reviewThreads"])
            .into_iter()
            .filter(|t| t["isResolved"].as_bool() != Some(true))
            .collect();
        let last = |t: &Value| -> String {
            nodes(&t["comments"])
                .last()
                .map_or(String::new(), |c| text(&c["author"], "login"))
        };
        let state = |wanted: &str| reviews.iter().filter(|r| r["state"] == wanted).count();
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Review {
            head: text(&commit, "oid"),
            checks: nodes(contexts).into_iter().map(check_of).collect(),
            decision: text(p, "reviewDecision"),
            approvals: count(state("APPROVED")),
            changes: count(state("CHANGES_REQUESTED")),
            threads: count(threads.len()),
            comments: count(threads.iter().filter(|t| last(t) != me).count()),
            said: pr_says(p),
        }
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

/// What one open PR needs, worst first: a word, its tone, and what to do next ("%d" stands for its number).
pub fn pr_status(state: &str, ci: Option<&Ci>, rv: &Review) -> (String, Tone, String) {
    let n = rv.comments;
    let s = |word: &str, tone: Tone, todo: &str| (word.to_string(), tone, todo.to_string());
    if state == "MERGED" {
        return s("merged", Tone::Green, "");
    }
    if let Some(ci) = ci.filter(|ci| ci.state == CiState::Failed) {
        let names = if ci.failed.is_empty() {
            String::new()
        } else {
            format!(" ({})", ci.failed.join(", "))
        };
        return s("CI failed", Tone::Red, &format!("Fix CI on PR #%d{names}"));
    }
    if rv.changes > 0 {
        return s(
            "changes asked",
            Tone::Red,
            "Make the changes asked for on PR #%d",
        );
    }
    if n > 0 {
        let plural = if n == 1 { "" } else { "s" };
        return (
            format!("{n} comment{plural}"),
            Tone::Red,
            format!("Answer {n} comment{plural} on PR #%d"),
        );
    }
    if ci.is_some_and(|ci| ci.state == CiState::Running) {
        return s(
            "CI running",
            Tone::Blue,
            "Wait for CI on PR #%d, then for its review",
        );
    }
    if rv.decision == "APPROVED" || (rv.decision.is_empty() && rv.approvals > 0) {
        return s("approved", Tone::Green, "Merge PR #%d");
    }
    s("in review", Tone::Amber, "Get PR #%d reviewed")
}

/// A todo line with its PR's number in place of "%d".
pub fn with_number(todo: &str, n: u64) -> String {
    todo.replacen("%d", &n.to_string(), 1)
}

/// How bad a PR's word is: 0 is the worst.
pub fn severity(word: &str) -> u32 {
    if word.ends_with("comment") || word.ends_with("comments") {
        return 2;
    }
    match word {
        "CI failed" => 0,
        "changes asked" => 1,
        "CI running" => 3,
        "approved" => 5,
        "merged" => 6,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn githubs_graphql_answer_as_plain_facts() {
        let raw = json!({"data": {"repository": {"pullRequest": {
            "author": {"login": "dev-one"}, "reviewDecision": "CHANGES_REQUESTED",
            "latestOpinionatedReviews": {"nodes": [{"state": "APPROVED", "author": {"login": "rev-a"}},
                {"state": "CHANGES_REQUESTED", "author": {"login": "rev-b"}}]},
            "reviewThreads": {"nodes": [
                {"isResolved": false, "comments": {"nodes": [{"author": {"login": "rev-b"}}]}},
                {"isResolved": false, "comments": {"nodes": [{"author": {"login": "dev-one"}}]}},
                {"isResolved": true, "comments": {"nodes": [{"author": {"login": "rev-a"}}]}}]},
            "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
                {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true},
                {"__typename": "CheckRun", "name": "scan", "status": "IN_PROGRESS", "conclusion": null, "isRequired": false},
                {"__typename": "CheckRun", "name": "old", "status": "COMPLETED", "conclusion": "CANCELLED", "isRequired": false},
                {"__typename": "StatusContext", "context": "stale-main", "state": "SUCCESS", "isRequired": true}]}}}}]},
        }}}});
        let info = Review::of(&raw);
        let checks: Vec<(&str, &str, bool)> = info
            .checks
            .iter()
            .map(|c| (c.name.as_str(), c.bucket.as_str(), c.required))
            .collect();
        assert_eq!(
            checks,
            [
                ("test", "fail", true),
                ("scan", "pending", false),
                ("old", "cancel", false),
                ("stale-main", "pass", true)
            ]
        );
        assert_eq!(
            (
                info.decision.as_str(),
                info.approvals,
                info.changes,
                info.threads,
                info.comments
            ),
            ("CHANGES_REQUESTED", 1, 1, 2, 1)
        );
        assert_eq!(Review::of(&json!({"errors": ["no"]})), Review::default());
    }
}
