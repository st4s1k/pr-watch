//! One PR's GraphQL node as its picture: every fact the states act on, and the author's name for the week's memory.
use crate::picture::{Checks, FailedCheck, Picture, Review, Say, StaleMain, Thread};
use crate::{conversation, news};
use prw_core::prkey::PrKey;
use serde_json::Value;

use super::ticket;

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
            url: text(review, &["url"]).into(),
            at: text(review, &["submittedAt"]).into(),
            lock: crate::lockline::of(text(review, &["body"])),
        })
        .collect();
    let (mut findings, mut unanswered) = (0, 0);
    let (mut threads, mut resolved_threads) = (Vec::new(), Vec::new());
    for thread in list(node, &["reviewThreads", "nodes"]) {
        let first = &thread["comments"]["nodes"][0];
        if is_me(text(first, &["author", "login"])) {
            let open = !thread["isResolved"].as_bool().unwrap_or(false);
            findings += u32::from(open);
            unanswered += u32::from(
                open && is_me(text(
                    thread["last"]["nodes"]
                        .as_array()
                        .and_then(|nodes| nodes.last())
                        .unwrap_or(&Value::Null),
                    &["author", "login"],
                )),
            );
        } else if thread["isResolved"].as_bool().unwrap_or(false) {
            resolved_threads.push(open_thread(thread, first, is_me));
        } else {
            threads.push(open_thread(thread, first, is_me));
        }
    }
    threads.extend(conversation::threads(node, me));
    let picture = Picture {
        key: PrKey::new(name, node["number"].as_u64().unwrap_or(0)).to_string(),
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
        created_at: text(node, &["createdAt"]).into(),
        updated_at: text(node, &["updatedAt"]).into(),
        description: text(node, &["body"]).into(),
        branch: text(node, &["headRefName"]).into(),
        merged_by: text(node, &["mergedBy", "login"]).into(),
        merge_commit: text(node, &["mergeCommit", "oid"]).into(),
        merged_at: text(node, &["mergedAt"]).into(),
        fork: node["isCrossRepository"].as_bool().unwrap_or(false),
        branch_there: node["headRef"].is_object(),
        behind_main: text(node, &["mergeStateStatus"]) == "BEHIND",
        conflicts: text(node, &["mergeable"]) == "CONFLICTING",
        checks: checks(node),
        findings,
        unanswered,
        teammate_comments: u32::try_from(threads.iter().filter(|t| !t.answered).count())
            .unwrap_or(u32::MAX),
        threads,
        resolved_threads,
        approvals: verdicts(&reviews).0,
        requested: list(node, &["reviewRequests", "nodes"])
            .iter()
            .map(|request| &request["requestedReviewer"])
            .filter_map(|who| {
                Some(text(who, &["login"]).to_string())
                    .filter(|login| !login.is_empty() && !login.ends_with("[bot]"))
                    .or_else(|| {
                        Some(text(who, &["slug"]).to_string()).filter(|slug| !slug.is_empty())
                    })
            })
            .collect(),
        waits: if verdicts(&reviews).1.is_some() {
            vec!["changes requested".into()]
        } else {
            Vec::new()
        },
        commits: u32::try_from(node["commits"]["totalCount"].as_u64().unwrap_or(0))
            .unwrap_or(u32::MAX),
        changes_url: verdicts(&reviews).1.unwrap_or_default().into(),
        stale_main: stale_main(node),
        said: news::said(node, me),
        resolved: news::resolved(node, me),
        reviews,
        ticket: ticket::find(
            text(node, &["headRefName"]),
            text(node, &["title"]),
            text(node, &["body"]),
        )
        .unwrap_or_default(),
        merge_state: text(node, &["mergeStateStatus"]).into(),
        ..Picture::default()
    };
    let name = text(node, &["author", "name"]);
    let who =
        (!author.is_empty() && !name.is_empty()).then(|| (author.to_string(), name.to_string()));
    (picture, who)
}

/// The last three comments of a thread, oldest first: what GitHub gave as the thread's `last`, else the comments it
/// gave (a thread of fewer comments is all there is).
fn last_comments(thread: &Value, is_me: &impl Fn(&str) -> bool) -> Vec<Say> {
    let given = |name: &str| list(&thread[name], &["nodes"]).to_vec();
    let mut said = given("last");
    if said.is_empty() {
        said = given("comments");
    }
    let from = said.len().saturating_sub(3);
    said[from..]
        .iter()
        .map(|one| Say {
            by: text(one, &["author", "login"]).into(),
            name: text(one, &["author", "name"]).into(),
            mine: is_me(text(one, &["author", "login"])),
            text: text(one, &["body"]).into(),
            at: text(one, &["createdAt"]).into(),
            url: text(one, &["url"]).into(),
            id: one["databaseId"].as_u64().unwrap_or(0),
        })
        .collect()
}

/// A teammate's thread: where it is, its first comment and its last three.
fn open_thread(thread: &Value, first: &Value, is_me: impl Fn(&str) -> bool) -> Thread {
    Thread {
        id: text(thread, &["id"]).into(),
        by: text(first, &["author", "login"]).into(),
        name: text(first, &["author", "name"]).into(),
        path: text(thread, &["path"]).into(),
        line: u32::try_from(thread["line"].as_u64().unwrap_or(0)).unwrap_or(0),
        outdated: thread["isOutdated"].as_bool().unwrap_or(false),
        body: text(first, &["body"]).into(),
        url: text(first, &["url"]).into(),
        at: text(first, &["createdAt"]).into(),
        answered: is_me(text(
            thread["last"]["nodes"]
                .as_array()
                .and_then(|nodes| nodes.last())
                .unwrap_or(&Value::Null),
            &["author", "login"],
        )),
        comments: last_comments(thread, &is_me),
        ..Thread::default()
    }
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
        let name = check_name(context);
        // the repo's Stale main check is a pill of its own (`stale_main`), never a check, red or not
        if name.eq_ignore_ascii_case("stale main") {
            continue;
        }
        if !name.is_empty() {
            checks.total += 1;
        }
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
            // a check run and a status context name the same things differently
            let either = |run: &str, status: &str| {
                [run, status]
                    .iter()
                    .map(|key| text(context, &[key]))
                    .find(|found| !found.is_empty())
                    .unwrap_or_default()
                    .to_string()
            };
            checks.rows.push(FailedCheck {
                name: either("name", "context"),
                url: either("detailsUrl", "targetUrl"),
                at: either("completedAt", "createdAt"),
            });
        } else if (!status.is_empty() && status != "COMPLETED")
            || ["PENDING", "EXPECTED"].contains(&state)
        {
            checks.pending += 1;
        }
    }
    checks
}

/// A check's name: a status context's or a check run's, trimmed.
fn check_name(context: &Value) -> &str {
    ["context", "name"]
        .iter()
        .map(|key| text(context, &[key]))
        .find(|found| !found.is_empty())
        .unwrap_or_default()
        .trim()
}

/// The repo's own "Stale main" check of the last commit (a status or a check run of that name), never CI.
fn stale_main(node: &Value) -> Option<StaleMain> {
    let contexts = list(
        &node["commits"]["nodes"][0],
        &["commit", "statusCheckRollup", "contexts", "nodes"],
    );
    let context = contexts
        .iter()
        .find(|context| check_name(context).eq_ignore_ascii_case("stale main"))?;
    let (status, conclusion, state) = (
        text(context, &["status"]),
        text(context, &["conclusion"]),
        text(context, &["state"]),
    );
    let word = if context.get("context").is_some() {
        match state {
            "SUCCESS" => "green",
            "PENDING" | "EXPECTED" => "pending",
            _ => "red",
        }
    } else if status != "COMPLETED" {
        "pending"
    } else if ["SUCCESS", "NEUTRAL", "SKIPPED"].contains(&conclusion) {
        "green"
    } else {
        "red"
    };
    let at = ["startedAt", "completedAt", "createdAt"]
        .iter()
        .map(|key| text(context, &[key]))
        .find(|found| !found.is_empty())
        .unwrap_or_default();
    Some(StaleMain {
        state: word.into(),
        text: text(context, &["description"]).chars().take(200).collect(),
        at: at.into(),
    })
}

/// (people whose last verdict approves, the page of the latest review that still asks for changes). A comment is no
/// verdict.
fn verdicts(reviews: &[Review]) -> (u32, Option<&str>) {
    let mut last: Vec<(&str, &str, &str)> = Vec::new();
    for review in reviews
        .iter()
        .filter(|r| ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"].contains(&r.state.as_str()))
    {
        last.retain(|(by, _, _)| *by != review.by);
        last.push((&review.by, &review.state, &review.url));
    }
    let approvals = last
        .iter()
        .filter(|(_, state, _)| *state == "APPROVED")
        .count();
    (
        u32::try_from(approvals).unwrap_or(0),
        last.iter()
            .rfind(|(_, state, _)| *state == "CHANGES_REQUESTED")
            .map(|(_, _, url)| *url),
    )
}
