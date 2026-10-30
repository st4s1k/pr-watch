//! One PR's GraphQL node as its picture: every fact the states act on, and the author's name for the week's memory.
use prw_pr::picture::{Checks, Picture, Review};
use serde_json::Value;

use crate::ticket;

fn text<'a>(node: &'a Value, path: &[&str]) -> &'a str {
    path.iter()
        .try_fold(node, |at, key| at.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn list<'a>(node: &'a Value, path: &[&str]) -> &'a [Value] {
    path.iter()
        .try_fold(node, |at, key| at.get(key))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The picture of the PR `name#number` and the author's (login, name) when GitHub gave one.
pub fn picture(name: &str, me: &str, node: &Value) -> (Picture, Option<(String, String)>) {
    let author = text(node, &["author", "login"]);
    let is_me = |login: &str| !me.is_empty() && login.eq_ignore_ascii_case(me);
    let reviews: Vec<Review> = list(node, &["reviews", "nodes"])
        .iter()
        .map(|review| Review {
            by: text(review, &["author", "login"]).into(),
            state: text(review, &["state"]).into(),
            head: text(review, &["commit", "oid"]).into(),
            mine: is_me(text(review, &["author", "login"])),
        })
        .collect();
    let (mut findings, mut teammate_comments) = (0, 0);
    for thread in list(node, &["reviewThreads", "nodes"]) {
        if thread["isResolved"].as_bool().unwrap_or(false) {
            continue;
        }
        match is_me(text(&thread["comments"]["nodes"][0], &["author", "login"])) {
            true => findings += 1,
            false => teammate_comments += 1,
        }
    }
    let picture = Picture {
        key: format!("{name}#{}", node["number"].as_u64().unwrap_or(0)),
        author: author.into(),
        mine: is_me(author),
        size: size(node),
        review_requested: list(node, &["reviewRequests", "nodes"])
            .iter()
            .any(|request| is_me(text(request, &["requestedReviewer", "login"]))),
        merged: node["merged"].as_bool().unwrap_or(false),
        closed: node["closed"].as_bool().unwrap_or(false),
        draft: node["isDraft"].as_bool().unwrap_or(false),
        head: text(node, &["headRefOid"]).into(),
        base: text(node, &["baseRefName"]).into(),
        title: text(node, &["title"]).into(),
        branch: text(node, &["headRefName"]).into(),
        behind_main: text(node, &["mergeStateStatus"]) == "BEHIND",
        conflicts: text(node, &["mergeable"]) == "CONFLICTING",
        checks: checks(node),
        findings,
        teammate_comments,
        approvals: verdicts(&reviews).0,
        waits: if verdicts(&reviews).1 {
            vec!["changes requested".into()]
        } else {
            Vec::new()
        },
        reviews,
        ticket: ticket::find(text(node, &["headRefName"]), text(node, &["title"]))
            .unwrap_or_default(),
        ..Picture::default()
    };
    let name = text(node, &["author", "name"]);
    let who =
        (!author.is_empty() && !name.is_empty()).then(|| (author.to_string(), name.to_string()));
    (picture, who)
}

/// Lines added plus lines deleted.
fn size(node: &Value) -> u32 {
    let lines = |key: &str| node[key].as_u64().unwrap_or(0);
    u32::try_from(lines("additions") + lines("deletions")).unwrap_or(u32::MAX)
}

/// The required checks of the last commit that failed and that have not finished.
fn checks(node: &Value) -> Checks {
    let mut checks = Checks::default();
    for context in list(
        &node["commits"]["nodes"][0],
        &["commit", "statusCheckRollup", "contexts", "nodes"],
    ) {
        if !context["isRequired"].as_bool().unwrap_or(false) {
            continue;
        }
        let (status, conclusion, state) = (
            text(context, &["status"]),
            text(context, &["conclusion"]),
            text(context, &["state"]),
        );
        if [
            "FAILURE",
            "TIMED_OUT",
            "CANCELLED",
            "ACTION_REQUIRED",
            "STARTUP_FAILURE",
            "ERROR",
        ]
        .contains(&conclusion)
            || ["FAILURE", "ERROR"].contains(&state)
        {
            checks.failing += 1;
        } else if (!status.is_empty() && status != "COMPLETED")
            || ["PENDING", "EXPECTED"].contains(&state)
        {
            checks.pending += 1;
        }
    }
    checks
}

/// (people whose last verdict approves, someone's last verdict asks for changes). A comment is no verdict.
fn verdicts(reviews: &[Review]) -> (u32, bool) {
    let mut last: Vec<(&str, &str)> = Vec::new();
    for review in reviews
        .iter()
        .filter(|r| ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"].contains(&r.state.as_str()))
    {
        last.retain(|(by, _)| *by != review.by);
        last.push((&review.by, &review.state));
    }
    let approvals = last
        .iter()
        .filter(|(_, state)| *state == "APPROVED")
        .count();
    (
        u32::try_from(approvals).unwrap_or(0),
        last.iter().any(|(_, state)| *state == "CHANGES_REQUESTED"),
    )
}
