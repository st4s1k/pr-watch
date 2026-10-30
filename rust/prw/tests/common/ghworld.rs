//! The fake gh's world for a read of GitHub: the GraphQL node of a PR, a repo's answers, and a world of them.
#![allow(dead_code)]
use serde_json::{json, Value};

/// `{"data": {"repository": {"pr<N>": node}}}` for the PRs given.
pub fn world_for(prs: &[(u32, Value)]) -> Value {
    let mut nodes = serde_json::Map::new();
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
