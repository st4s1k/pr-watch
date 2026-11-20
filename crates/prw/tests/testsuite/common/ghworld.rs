//! The fake gh's world for a read of GitHub: the GraphQL node of a PR, a repo's answers, and a world of them.
#![allow(dead_code)]
use prw_core::session::Kind;
use serde_json::{json, Value};

use super::session_id;

/// `{"data": {"repository": {"defaultBranchRef": {"name": "main"}, "pr<N>": node}}}` for the PRs given.
pub fn world_for(prs: &[(u32, Value)]) -> Value {
    let mut nodes = serde_json::Map::new();
    nodes.insert("defaultBranchRef".into(), json!({"name": "main"}));
    for (number, node) in prs {
        nodes.insert(format!("pr{number}"), node.clone());
    }
    json!({"data": {"repository": nodes}})
}

/// One PR's node as GitHub gives it, quiet; `extra` replaces or adds fields.
pub fn node(number: u32, author: &str, title: &str, extra: Value) -> Value {
    let mut node = json!({
        "number": number, "title": title, "headRefName": format!("feature/x-{number}"), "baseRefName": "main",
        "headRefOid": format!("h{number}"), "isDraft": false, "merged": false, "closed": false,
        "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "additions": 10, "deletions": 2,
        "author": {"login": author, "name": format!("Name of {author}")},
        "reviewRequests": {"nodes": []}, "reviews": {"nodes": []}, "reviewThreads": {"nodes": []},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": []}}}}]},
    });
    for (name, value) in extra.as_object().expect("extra") {
        node[name] = value.clone();
    }
    node
}

/// An answer of the fake gh's world.
pub fn answer(args: &[&str], has: &[&str], stdout: String) -> Value {
    json!({"args": args, "has": has, "stdout": stdout})
}

/// Main's own checks as the read's `--jq` gives them: one finished run with this `conclusion` ("success", "failure").
pub fn main_checks(conclusion: &str) -> Value {
    commit_checks(
        "main",
        json!([{"name": "build", "status": "completed", "conclusion": conclusion, "url": null,
            "sha": "abc1234", "started": null, "completed": "2026-11-02T09:00:00Z"}]),
    )
}

/// The check runs of one commit (or of "main"), as the read's `--jq` gives them.
pub fn commit_checks(commit: &str, runs: Value) -> Value {
    let path = format!("repos/acme/orders/commits/{commit}/check-runs?per_page=100");
    answer(&["api", &path], &[], runs.to_string())
}

/// GitHub's world for a check: these PRs are open, and each answers with its node.
pub fn open_prs(s: &testkit::Sandbox, prs: &[(u32, Value)]) {
    open_prs_with(s, prs, vec![]);
}

/// The same, with more answers of the world that come first (a write, a search, a run).
pub fn open_prs_with(s: &testkit::Sandbox, prs: &[(u32, Value)], more: Vec<Value>) {
    let open: String = prs
        .iter()
        .map(|(number, _)| format!("{number}\n"))
        .collect();
    let mut answers = more;
    answers.extend(before_a_push(
        &prs.iter().map(|(number, _)| *number).collect::<Vec<_>>(),
    ));
    answers.extend([
        // no PR of yours merged into main, unless a test says so
        answer(&["pr", "list"], &["--state", "merged"], "[]".into()),
        thread_quiet(),
        answer(
            &["api", "graphql"],
            &["addPullRequestReviewThreadReply"],
            "{}".into(),
        ),
        answer(
            &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
            &[],
            open,
        ),
        answer(
            &["api", "graphql"],
            &["name=orders"],
            world_for(prs).to_string(),
        ),
    ]);
    s.world(&json!({ "answers": answers }).to_string());
}

/// What a rebase asks before it pushes: who gh posts as (you), and who made the commits of each PR (one, by you).
pub fn before_a_push(numbers: &[u32]) -> Vec<Value> {
    let commits =
        json!([{"author": {"login": "me"}, "commit": {"author": {"email": "me@example.test"}}}]);
    let mut answers = vec![answer(&["api", "user"], &[], "me\n".into())];
    answers.extend(numbers.iter().map(|number| {
        let path = format!("repos/acme/orders/pulls/{number}/commits?per_page=100");
        answer(&["api", &path], &[], commits.to_string())
    }));
    answers
}

/// Your PR `number` at `head` on `branch`, built on `base`; `merge` is what GitHub says of it: `clean`, `behind` or
/// `conflict`.
pub fn mine(number: u32, (head, branch, base): (&str, &str, &str), merge: &str) -> (u32, Value) {
    let (mergeable, status) = match merge {
        "behind" => ("MERGEABLE", "BEHIND"),
        "conflict" => ("CONFLICTING", "DIRTY"),
        _ => ("MERGEABLE", "CLEAN"),
    };
    let title = if branch == "feature/y-168" {
        "ORD-6 Add the other thing"
    } else {
        "ORD-5 Add the thing"
    };
    let extra = json!({"headRefOid": head, "headRefName": branch, "baseRefName": base,
        "mergeable": mergeable, "mergeStateStatus": status});
    (number, node(number, "me", title, extra))
}

/// The PR's review threads, none yet: what `end-pass` reads to head its triage note.
pub fn no_threads() -> Value {
    answer(
        &["api", "graphql"],
        &["reviewThreads(first: 100)"],
        json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": []}}}}})
            .to_string(),
    )
}

/// The answer to the read of a thread just before a reply is posted in it: nothing new there.
pub fn thread_quiet() -> Value {
    answer(
        &["api", "graphql"],
        &["node(id: $thread)"],
        json!({"data": {"node": {"isResolved": false, "comments": {"nodes": [
            {"createdAt": "2020-01-01T00:00:00Z", "author": {"login": "ann"}}]}}}})
        .to_string(),
    )
}

/// PR Watch has worked on `ticket`: its plan session is in the database (ended), so a PR of the ticket is one of its
/// own, not one you opened by hand.
pub fn ticket_session(s: &testkit::Sandbox, ticket: &str) {
    // the first command makes the database
    let run = s.prw(&["state", "list", "pr", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.execute(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, 'plan', ?2, '', '', '', '', 1, 'ended')",
        [session_id(Kind::Plan, ticket, "", ""), ticket],
    )
    .unwrap();
}
