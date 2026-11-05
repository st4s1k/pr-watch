//! The teammates' open comments on a PR of yours: each thread, and the threads in groups per author.
use serde_json::{json, Value};

use crate::read::Card;

/// The people whose last verdict asks for changes.
fn changes_asked(card: &Card) -> Vec<&str> {
    let mut last: Vec<(&str, &str)> = Vec::new();
    for review in card
        .pic
        .reviews
        .iter()
        .filter(|r| ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"].contains(&r.state.as_str()))
    {
        last.retain(|(by, _)| *by != review.by);
        last.push((&review.by, &review.state));
    }
    last.into_iter()
        .filter(|(_, state)| *state == "CHANGES_REQUESTED")
        .map(|(by, _)| by)
        .collect()
}

/// The threads in groups per author, in the order the authors first appear: {by, name, count, ids}.
fn groups(card: &Card) -> Vec<Value> {
    let mut found: Vec<(&str, &str, Vec<&str>)> = Vec::new();
    for thread in &card.pic.threads {
        match found.iter_mut().find(|(by, ..)| *by == thread.by) {
            Some((.., ids)) => ids.push(&thread.id),
            None => found.push((&thread.by, &thread.name, vec![&thread.id])),
        }
    }
    found
        .into_iter()
        .map(|(by, name, ids)| json!({"by": by, "name": name, "count": ids.len(), "ids": ids}))
        .collect()
}

/// {count, items, changesRequested, threads, groups}: `items` are the card's open comment rows.
pub fn from_reviewers(card: &Card) -> Value {
    let threads: Vec<Value> = card
        .pic
        .threads
        .iter()
        .enumerate()
        .map(|(n, t)| {
            json!({
                "id": t.id, "label": format!("c{}", n + 1), "path": t.path, "line": t.line, "by": t.by, "name": t.name,
                "url": t.url, "kind": if t.kind.is_empty() { "thread" } else { &t.kind }, "resolved": false,
                "outdated": t.outdated, "answered": t.answered,
                "comments": [{"by": t.by, "mine": false, "body": t.body, "at": t.at, "url": t.url}],
                "said": card.said[&t.id],
            })
        })
        .collect();
    let items = card
        .items
        .iter()
        .filter(|item| item.kind == "comment")
        .count();
    json!({
        "count": card.pic.teammate_comments, "items": items, "changesRequested": changes_asked(card),
        "threads": threads, "groups": groups(card),
    })
}
