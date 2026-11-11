//! What waits for your decision on a PR of yours, where each finding's debate stands, and the changes handed to the
//! fix session: the card's `calls`, `settle` and `handed`.
use prw_pr::items::mark_of;
use serde_json::{json, Map, Value};

use crate::read::{Card, Item};

fn findings(card: &Card) -> impl Iterator<Item = &Item> {
    card.items.iter().filter(|item| item.kind == "finding")
}

/// `[{key, id, text}]`: the findings gone to you first, then the comments your session left to you.
pub fn calls(card: &Card) -> Vec<Value> {
    let found = findings(card)
        .filter(|item| item.state == "your_call")
        .map(|item| {
            let why = if item.said.is_empty() { "no agreement" } else { &item.said };
            json!({"key": format!("call:{}:{}", item.id, card.since), "id": item.id, "text": format!("{}: {why}", item.id)})
        });
    let comments = card
        .pic
        .threads
        .iter()
        .filter(|thread| card.said[&thread.id]["state"] == "your call")
        .map(|thread| {
            let (label, why) = (card.pic.label(&thread.id), card.said[&thread.id]["why"].as_str().unwrap_or_default());
            let why = if why.is_empty() { "your session asks you" } else { why };
            json!({"key": format!("comment:{}:{}", thread.id, why), "id": label, "text": format!("{label} from {}: {why}", thread.by)})
        });
    found.chain(comments).collect()
}

/// The changes handed to the fix session (`prw change`), in the order handed; `done` once the fix session said so.
pub fn handed(card: &Card) -> Vec<Value> {
    card.items
        .iter()
        .filter(|item| item.kind == "change")
        .map(|item| {
            let pushed = ["pushed", "done"].contains(&item.state.as_str());
            let over = matches!(item.state.as_str(), "left_as_is" | "not_relevant");
            let done = (item.state != "open" && !over && !item.said.is_empty())
                .then(|| json!({"did": item.said, "pushed": pushed}));
            let closed = match (item.closed.is_empty(), over) {
                (false, _) => Some(item.closed.clone()),
                (true, true) => Some(mark_of(&item.state).to_string()),
                (true, false) => None,
            };
            let said = |name: &str| item.detail[name].as_str().unwrap_or_default().to_string();
            json!({
                "id": item.id, "closed": closed, "what": item.what, "why": said("why"), "by": said("by"),
                "finding": said("finding"), "at": item.found, "done": done,
            })
        })
        .collect()
}

fn open_change(item: &Item) -> bool {
    item.kind == "change" && item.state == "open"
}

/// A finding's line on its card: the kind the page colours it by, and its words; none while it is still open.
fn line(item: &Item) -> Option<Value> {
    let said = |otherwise: &str| {
        if item.said.is_empty() {
            otherwise.to_string()
        } else {
            item.said.clone()
        }
    };
    let (kind, text) = match (mark_of(&item.state), item.state.as_str()) {
        ("done" | "fixed locally", _) => ("fixed", "fixed, checked by the review".to_string()),
        ("not relevant", _) => ("settled", "agreed: not a problem".to_string()),
        ("left as is", _) => (
            "left",
            format!("left as is: {}", said("what stays open was not said")),
        ),
        (_, "your_call") => ("call", format!("your call · {}", said("no agreement"))),
        (_, "agreed") => ("agreed", "your session builds it".to_string()),
        (_, "debating") => ("debating", "debating".to_string()),
        _ => return None,
    };
    let mut one = json!({"kind": kind, "text": text});
    if kind == "call" {
        one["review"] = json!("");
        one["session"] = json!("");
    }
    Some(one)
}

/// `{findings: {id: line}, top}`: the first line of the card says "all agreed · ready to push" once nothing is open and
/// a fix is staged for your push; while a comment, a handed change or a conflict is open it is not all agreed.
pub fn settle(card: &Card) -> Value {
    let lines: Map<String, Value> = findings(card)
        .filter_map(|item| Some((item.id.clone(), line(item)?)))
        .collect();
    let elsewhere =
        card.pic.teammate_comments > 0 || card.items.iter().any(open_change) || card.pic.conflicts;
    let agreed = findings(card).all(|item| !mark_of(&item.state).is_empty())
        && findings(card).any(|item| mark_of(&item.state) == "fixed locally");
    json!({"findings": lines, "top": if agreed && !elsewhere { "all agreed · ready to push" } else { "" }})
}
