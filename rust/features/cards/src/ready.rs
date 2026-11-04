//! When a PR of yours is ready, and what is missing when it is not: the open points in their order, each with its
//! words and who must act, then the teammates' approval. All from the kept state and picture.
use serde_json::{json, Value};

use crate::read::Card;

fn plural(count: u32, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

/// A point: its words end with the owner unless `named` is false.
fn point(number: u32, kind: &str, say: &str, owner: &str, act: Option<&str>) -> Value {
    let mut item =
        json!({"point": number, "kind": kind, "say": format!("{say} · {owner}"), "owner": owner});
    if let Some(act) = act {
        item["act"] = json!(act);
    }
    item
}

fn missing(card: &Card) -> Vec<Value> {
    let (pic, owner) = (&card.pic, card.owner_name());
    let mut found = Vec::new();
    if !pic.reviewed() {
        found.push(json!({"point": 1, "kind": "unreviewed", "say": "No private review of this head", "owner": "the review"}));
    } else if pic.findings > 0 {
        found.push(point(
            1,
            "findings",
            &plural(pic.findings, "finding"),
            &owner,
            Some("Send to my session"),
        ));
    }
    if pic.teammate_comments > 0 {
        found.push(point(
            2,
            "comments",
            &plural(pic.teammate_comments, "comment"),
            &owner,
            Some("Send to my session"),
        ));
    }
    if pic.draft {
        found.push(point(
            6,
            "draft",
            "It is a draft",
            "you",
            Some("Mark it ready on GitHub"),
        ));
    }
    if pic.checks.failing > 0 {
        found.push(point(
            6,
            "failing",
            &plural(pic.checks.failing, "required check failing"),
            &owner,
            Some("Re-run"),
        ));
    } else if pic.checks.pending > 0 {
        found.push(point(6, "running", "Required checks run", "GitHub", None));
    }
    if pic.conflicts {
        found.push(point(
            6,
            "conflict",
            &format!(
                "Conflicts with {}",
                if pic.base.is_empty() {
                    "main"
                } else {
                    &pic.base
                }
            ),
            &owner,
            Some("Rebase now"),
        ));
    } else if pic.behind_main {
        found.push(point(
            6,
            "behind",
            "Behind main",
            &owner,
            Some("Rebase now"),
        ));
    }
    if ["your_call", "merge_refused"].contains(&card.state.as_str()) {
        found.push(point(
            7,
            "calls",
            "Waits for your call",
            "you",
            Some("Answer it in its box"),
        ));
    }
    found
}

/// {ready, approval, missing: [{point, kind, say, owner, act?}], line: {state, left, items}}.
pub fn ready(card: &Card) -> Value {
    let missing = missing(card);
    let approved = card.pic.approvals > 0;
    let mut items = missing.clone();
    if !approved {
        items.push(json!({"point": 0, "kind": "approval", "say": "a teammate's approval", "owner": "teammates"}));
    }
    let state = if items.is_empty() { "ready" } else { "open" };
    json!({
        "ready": missing.is_empty(), "approval": approved, "missing": missing,
        "line": {"state": state, "left": items.len(), "items": items},
    })
}
