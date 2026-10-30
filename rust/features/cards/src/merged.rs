//! The merged PRs of the last day, others' and yours, as the page's Merged lists read them.
use serde_json::{json, Value};

use crate::read::Card;

const DAY: i64 = 86_400;

/// One merged PR: its title, branch and link. Nothing on GitHub is read for it, so a branch's state stays unknown.
fn one(card: &Card, url: &str) -> Value {
    let pic = &card.pic;
    json!({
        "repo": card.repo, "number": card.number, "title": pic.title, "url": url, "branch": pic.branch,
        "author": pic.author, "authorName": pic.author, "mergedAt": prw_core::clock::stamp(card.since),
        "newCommits": [], "moreCommits": false, "branchState": if card.branch_deleted { "deleted" } else { "" },
        "usedBy": [], "refused": null,
    })
}

/// {prs: others', mine: yours}, newest first; `link` gives a PR's address.
pub fn list(cards: &[Card], now: i64, link: impl Fn(&Card) -> String) -> Value {
    let mut merged: Vec<&Card> = cards
        .iter()
        .filter(|card| card.ended && card.pic.merged && !card.gone && now - card.since <= DAY)
        .collect();
    merged.sort_by_key(|card| -card.since);
    let (mine, others): (Vec<&Card>, Vec<&Card>) = merged.into_iter().partition(|c| c.pic.mine);
    let shown = |list: Vec<&Card>| -> Vec<Value> {
        list.iter().map(|card| one(card, &link(card))).collect()
    };
    json!({"prs": shown(others), "mine": shown(mine)})
}
