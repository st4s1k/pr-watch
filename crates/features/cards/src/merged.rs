//! The merged PRs that stay on the page ("Merged PRs stay for"), others' and yours, as the page's Merged lists read
//! them: each with who merged it and what its branch allows (`branchState`):
//!   there    Delete branch is offered
//!   deleted  gone on GitHub (here or elsewhere)
//!   fork     it lives in another repo, never offered
//!   used     an open PR is based on it or opened from it (GitHub would close that PR); `usedBy` names them
use std::collections::HashMap;

use serde_json::{json, Value};

use crate::card::Card;

/// Where a card's repo is on GitHub and who you are there.
pub struct Place {
    pub url: String,
    pub me: String,
}

/// The open PRs on each (repo, branch), by number: those based on it, and yours opened from it.
fn open_on(cards: &[Card]) -> HashMap<(&str, &str), Vec<u64>> {
    let mut found: HashMap<(&str, &str), Vec<u64>> = HashMap::new();
    for card in cards.iter().filter(|card| card.open()) {
        let pic = &card.pic;
        let from = (pic.mine && !pic.fork).then_some(pic.branch.as_str());
        for branch in [Some(pic.base.as_str()), from].into_iter().flatten() {
            if !branch.is_empty() {
                found
                    .entry((card.repo.as_str(), branch))
                    .or_default()
                    .push(card.number);
            }
        }
    }
    for numbers in found.values_mut() {
        numbers.sort_unstable();
        numbers.dedup();
    }
    found
}

impl Place {
    /// One merged PR `card`: its title, branch and link, who merged it and what its branch allows.
    fn row(&self, card: &Card, used: &[u64]) -> Value {
        let pic = &card.pic;
        let state = if pic.fork {
            "fork"
        } else if card.merge.branch_deleted || !pic.branch_there {
            "deleted"
        } else if used.is_empty() {
            "there"
        } else {
            "used"
        };
        json!({
            "repo": card.repo, "number": card.number, "title": pic.title, "url": self.url, "branch": pic.branch,
            "author": pic.author, "authorName": card.author_name, "mergedAt": prw_core::clock::stamp(card.since),
            "mergedBy": (!pic.merged_by.is_empty()).then_some(&pic.merged_by),
            "byYou": !pic.merged_by.is_empty() && pic.merged_by.eq_ignore_ascii_case(&self.me),
            "fork": pic.fork, "branchThere": pic.branch_there,
            "newCommits": [], "moreCommits": false, "branchState": state, "usedBy": used,
            "refused": (state != "deleted" && !card.merge.branch_refused.is_empty()).then_some(&card.merge.branch_refused),
        })
    }
}

/// {prs: others', mine: yours}, newest first, of those merged within `keep` seconds of `now` (0: none); `place`
/// gives a PR's address and your login in its repo.
pub fn list(cards: &[Card], (now, keep): (i64, i64), place: impl Fn(&Card) -> Place) -> Value {
    let used = open_on(cards);
    let mut merged: Vec<&Card> = cards
        .iter()
        .filter(|card| {
            keep > 0
                && card.ended
                && card.pic.merged
                && !card.merge.gone
                && now - card.since <= keep
        })
        .collect();
    merged.sort_by_key(|card| -card.since);
    let (mine, others): (Vec<&Card>, Vec<&Card>) = merged.into_iter().partition(|c| c.pic.mine);
    let shown = |list: Vec<&Card>| -> Vec<Value> {
        list.iter()
            .map(|card| {
                let on = used.get(&(card.repo.as_str(), card.pic.branch.as_str()));
                place(card).row(card, on.map_or(&[][..], Vec::as_slice))
            })
            .collect()
    };
    json!({"prs": shown(others), "mine": shown(mine)})
}
