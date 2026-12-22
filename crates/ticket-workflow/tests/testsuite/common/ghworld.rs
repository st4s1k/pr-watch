#![allow(dead_code)]
use prw_core::session::Kind;
use serde_json::{json, Value};

use super::session_id;

pub fn world_for(prs: &[(u32, Value)]) -> Value {
    let mut nodes = serde_json::Map::new();
    nodes.insert("defaultBranchRef".into(), json!({"name": "main"}));
    nodes.insert("pullRequest".into(), json!({"reviewThreads": no_nodes()}));
    for (number, node) in prs {
        nodes.insert(format!("pr{number}"), whole_node(node.clone()));
    }
    json!({"data": {"repository": nodes}})
}

pub fn node(number: u32, author: &str, title: &str, extra: &Value) -> Value {
    let mut node = json!({
        "number": number, "title": title, "headRefName": format!("feature/x-{number}"), "baseRefName": "main",
        "headRefOid": format!("a{number:06}"), "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN",
        "additions": 10, "deletions": 2,
        "author": {"login": author, "name": format!("Name of {author}")},
    });
    for (name, value) in extra.as_object().expect("extra") {
        node[name] = value.clone();
    }
    whole_node(node)
}

pub fn whole_node(mut node: Value) -> Value {
    fill(
        &mut node,
        json!({"number": 0, "title": "", "body": "", "createdAt": "", "updatedAt": "", "headRefName": "",
            "baseRefName": "", "headRefOid": "", "isDraft": false, "merged": false, "mergedAt": null,
            "mergeCommit": null, "mergedBy": null, "isCrossRepository": false, "headRef": null, "closed": false,
            "mergeable": "", "mergeStateStatus": "", "additions": 0, "deletions": 0, "author": null, "timelineItems": {"nodes": []}}),
    );
    whole_author(&mut node);
    each(&mut node, "comments", |comment| {
        fill(
            comment,
            json!({"id": "", "url": "", "createdAt": "", "body": "", "isMinimized": false, "author": null}),
        );
        whole_author(comment);
    });
    each(&mut node, "reviews", |review| {
        fill(
            review,
            json!({"id": "", "url": "", "state": "", "body": "", "submittedAt": null, "createdAt": "",
                "authorAssociation": "MEMBER", "author": null, "commit": null}),
        );
        whole_author(review);
    });
    each(&mut node, "reviewRequests", |request| {
        fill(request, json!({"requestedReviewer": null}));
        let who = &mut request["requestedReviewer"];
        if who.is_object() {
            let kind = if who.get("slug").is_some() {
                "Team"
            } else {
                "User"
            };
            fill(who, json!({"__typename": kind}));
        }
    });
    each(&mut node, "reviewThreads", whole_thread);
    whole_commits(&mut node);
    node
}

fn whole_thread(thread: &mut Value) {
    fill(
        thread,
        json!({"id": "", "isResolved": false, "isOutdated": false, "path": "", "line": null, "resolvedBy": null}),
    );
    let all = thread["comments"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let total = thread["comments"]["totalCount"]
        .as_u64()
        .unwrap_or(all.len() as u64);
    thread["comments"] = json!({"nodes": all[..all.len().min(1)]});
    for page in ["comments", "last"] {
        each(thread, page, |say| {
            fill(
                say,
                json!({"databaseId": null, "author": null, "body": "", "url": "", "createdAt": ""}),
            );
            let created = say["createdAt"].clone();
            fill(say, json!({"publishedAt": created}));
            whole_author(say);
        });
    }
    thread["comments"]["totalCount"] = total.into();
}

fn whole_commits(node: &mut Value) {
    fill(
        node,
        json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": null}}]}}),
    );
    let nodes = &mut node["commits"]["nodes"];
    let count = nodes.as_array().map_or(0, Vec::len);
    if let Some(rollup) = nodes
        .pointer_mut("/0/commit/statusCheckRollup")
        .filter(|rollup| rollup.is_object())
    {
        each(rollup, "contexts", whole_context);
    }
    fill(&mut node["commits"], json!({"totalCount": count}));
}

fn whole_context(context: &mut Value) {
    let whole = if context.get("context").is_some() {
        json!({"__typename": "StatusContext", "targetUrl": null, "description": null, "createdAt": null,
            "state": "", "isRequired": false})
    } else {
        json!({"__typename": "CheckRun", "name": "", "detailsUrl": null, "startedAt": null, "completedAt": null,
            "status": "", "conclusion": null, "isRequired": false})
    };
    fill(context, whole);
}

fn whole_author(node: &mut Value) {
    if node["author"].is_object() {
        fill(
            &mut node["author"],
            json!({"__typename": "User", "name": null}),
        );
    }
}

fn each(node: &mut Value, list: &str, mut change: impl FnMut(&mut Value)) {
    if node[list]["nodes"].is_null() {
        node[list] = json!({"nodes": []});
    }
    let nodes = node[list]["nodes"].as_array_mut().expect("a list");
    nodes.iter_mut().for_each(&mut change);
    let count = nodes.len();
    node[list]["totalCount"] = count.into();
}

fn fill(node: &mut Value, whole: Value) {
    let (Some(node), Value::Object(whole)) = (node.as_object_mut(), whole) else {
        panic!("a node");
    };
    for (name, value) in whole {
        node.entry(name).or_insert(value);
    }
}

pub fn answer(_args: &[&str], has: &[&str], stdout: &str) -> Value {
    json!({"call": "POST graphql", "has": has, "body": stdout})
}

pub fn api(call: &str, has: &[&str], body: &str) -> Value {
    json!({"call": call, "has": has, "body": body})
}

pub fn user(login: &str) -> Value {
    json!({"call": "GET user", "body": {"login": login}})
}

pub fn open_list(repo: &str, numbers: &[u32]) -> Value {
    let (owner, name) = repo.split_once('/').unwrap_or(("", repo));
    let nodes: Vec<Value> = numbers.iter().map(|n| json!({"number": n})).collect();
    json!({
        "call": "POST graphql",
        "has": [
            format!("owner={owner}"),
            format!("name={name}"),
            "pullRequests(states: [OPEN]",
        ],
        "body": {
            "data": {
                "repository": {
                    "defaultBranchRef": null,
                    "pullRequests": {
                        "pageInfo": {"hasNextPage": false, "endCursor": null},
                        "nodes": nodes,
                    }
                }
            }
        }
    })
}

pub fn pr_facts(
    repo: &str,
    number: u32,
    state: &str,
    head: &str,
    author: &str,
    base: &str,
    default_branch: &str,
) -> Value {
    json!({
        "call": format!("GET repos/{repo}/pulls/{number}"),
        "body": {
            "state": state,
            "head": {"sha": head},
            "user": {"login": author},
            "base": {"ref": base, "repo": {"default_branch": default_branch}}
        }
    })
}

pub fn no_reviews(repo: &str, number: u32) -> Value {
    json!({"call": format!("GET repos/{repo}/pulls/{number}/reviews?"), "body": []})
}

pub fn no_notes(repo: &str, number: u32) -> Value {
    json!({"call": format!("GET repos/{repo}/issues/{number}/comments?"), "body": []})
}

pub fn again(node: &Value) -> Value {
    json!({"call": "POST graphql", "has": ["again: pullRequest"],
        "body": {"data": {"repository": {"again": node}}}})
}

pub fn pr_list(nodes: &Value, has: &[&str]) -> Value {
    let mut wanted = vec!["pullRequests(states", "headRefName: $head"];
    wanted.extend_from_slice(has);
    json!({"call": "POST graphql", "has": wanted,
        "body": {"data": {"repository": {"pullRequests": {"nodes": nodes}}}}})
}

pub fn merged_by_me(nodes: &Value) -> Value {
    json!({"call": "POST graphql", "has": ["is:merged author:"],
        "body": {"data": {"search": {"nodes": nodes}}}})
}

pub fn base_tip(sha: &str) -> Value {
    answer(
        &["api", "graphql"],
        &["b0: ref(qualifiedName"],
        &json!({"data": {"repository": {"b0": {"target": {"oid": sha}}}}}).to_string(),
    )
}

pub fn compared(tip: &str, head: &str, behind: u32) -> Value {
    json!({
        "call": format!("GET repos/acme/orders/compare/{tip}...{head}?per_page=1"),
        "body": {"behind_by": behind, "merge_base_commit": {"sha": "abcdef1234"}}
    })
}

pub fn main_checks(conclusion: &str) -> Value {
    main_runs(
        &json!([{"name": "build", "status": "completed", "conclusion": conclusion, "url": null,
            "sha": "abc1234", "started": null, "completed": "2026-11-02T09:00:00Z"}]),
    )
}

pub fn main_runs(runs: &Value) -> Value {
    let nodes: Vec<Value> = runs
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| {
            let upper = |key: &str| one[key].as_str().map(str::to_uppercase);
            json!({"__typename": "CheckRun", "name": one["name"], "detailsUrl": one["url"],
                "startedAt": one["started"], "completedAt": one["completed"],
                "status": upper("status"), "conclusion": upper("conclusion"),
                "checkSuite": {"app": {"slug": "github-actions"}, "workflowRun": {"workflow": {"name": "ci"}}}})
        })
        .collect();
    let oid = runs[0]["sha"].as_str().unwrap_or_default();
    json!({"call": "POST graphql", "has": ["mainRuns: ref("],
        "body": {"data": {"repository": {"mainRuns": {"target": {"oid": oid, "statusCheckRollup": {"contexts": {
            "pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": nodes}}}}}}}})
}

pub fn commit_checks(commit: &str, runs: &Value) -> Value {
    let mapped: Vec<Value> = runs
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| {
            let mut item = serde_json::Map::new();
            for (key, value) in one.as_object().expect("a check run") {
                let target = match key.as_str() {
                    "url" => "details_url",
                    "sha" => "head_sha",
                    "started" => "started_at",
                    "completed" => "completed_at",
                    other => other,
                };
                item.insert(target.into(), value.clone());
            }
            Value::Object(item)
        })
        .collect();
    json!({
        "call": format!("GET repos/acme/orders/commits/{commit}/check-runs?per_page=100"),
        "body": {"check_runs": mapped}
    })
}

pub fn open_prs(s: &testkit::Sandbox, prs: &[(u32, Value)]) {
    open_prs_with(s, prs, vec![]);
}

pub fn open_prs_with(s: &testkit::Sandbox, prs: &[(u32, Value)], more: Vec<Value>) {
    let numbers: Vec<u32> = prs.iter().map(|(number, _)| *number).collect();
    let mut answers = more;
    answers.extend(before_a_push(&numbers));
    answers.extend([
        merged_by_me(&json!([])),
        thread_quiet(),
        answer(
            &["api", "graphql"],
            &["addPullRequestReviewThreadReply"],
            "{}",
        ),
        open_list("acme/orders", &numbers),
        answer(
            &["api", "graphql"],
            &["name=orders"],
            &world_for(prs).to_string(),
        ),
    ]);
    s.world(&json!({ "answers": answers }).to_string());
}

pub fn before_a_push(numbers: &[u32]) -> Vec<Value> {
    let commits =
        json!([{"author": {"login": "me"}, "commit": {"author": {"email": "me@example.test"}}}]);
    let mut answers = vec![user("me")];
    answers.extend(numbers.iter().map(|number| {
        let path = format!("GET repos/acme/orders/pulls/{number}/commits?per_page=100");
        api(&path, &[], &commits.to_string())
    }));
    answers
}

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
    (number, node(number, "me", title, &extra))
}

pub fn approved_on_main(node: &mut Value) {
    node["reviewDecision"] = json!("APPROVED");
    node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "StatusContext", "context": "Stale main", "state": "SUCCESS", "isRequired": true,
        "description": "Checks run on the latest main", "createdAt": "2026-11-02T08:00:00Z"}]}}}}]});
}

pub fn no_threads() -> Value {
    answer(
        &["api", "graphql"],
        &["reviewThreads(first: 100)"],
        &threads(vec![]),
    )
}

fn no_nodes() -> Value {
    json!({"totalCount": 0, "nodes": []})
}

pub fn threads(mut nodes: Vec<Value>) -> String {
    for node in &mut nodes {
        let fields = node.as_object_mut().expect("a thread");
        for name in ["resolvedBy", "line"] {
            fields.entry(name).or_insert(Value::Null);
        }
        let comments = node["comments"]["nodes"].as_array_mut().expect("comments");
        for comment in comments.iter_mut() {
            let fields = comment.as_object_mut().expect("a comment");
            fields.entry("url").or_insert_with(|| "".into());
        }
        let count = comments.len();
        node["comments"]["totalCount"] = count.into();
    }
    json!({"data": {"repository": {"pullRequest": {"reviewThreads":
        {"totalCount": nodes.len(), "nodes": nodes}}}}})
    .to_string()
}

pub fn thread_quiet() -> Value {
    answer(
        &["api", "graphql"],
        &["node(id: $thread)"],
        &json!({"data": {"node": {"isResolved": false, "comments": {"nodes": [
            {"createdAt": "2020-01-01T00:00:00Z", "author": {"login": "ann"}}]}}}})
        .to_string(),
    )
}

pub fn ticket_session(s: &testkit::Sandbox, ticket: &str) {
    let run = s.prw(&["state", "list", "pr", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
    db.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, 'plan', ?2, '', '', '', '', 1, 'ended')",
            [session_id(Kind::Plan, ticket, "", ""), ticket],
        )
    })
    .unwrap();
}

pub fn review_session(s: &testkit::Sandbox, id: &str, pr: &str) {
    let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
    db.write(|tx| {
        tx.exec(
            "INSERT OR IGNORE INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, 'review', '', ?2, '', '', '', 1, 'ended')",
            [id, pr],
        )
    })
    .unwrap();
}
