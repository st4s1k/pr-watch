use std::collections::HashMap;

use serde_json::{json, Value};

use crate::card::Card;

pub struct Place {
    pub url: String,
    pub me: String,
    pub deploys: Value,
}

fn open_on(cards: &[Card]) -> HashMap<(&str, &str), Vec<prw_types::PrNumber>> {
    let mut found: HashMap<(&str, &str), Vec<prw_types::PrNumber>> = HashMap::new();
    for card in cards.iter().filter(|card| card.open()) {
        let pic = &card.pic;
        let from = (pic.mine && !pic.branch_state.fork).then_some(pic.branch.as_str());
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
    fn row(&self, card: &Card, used: &[prw_types::PrNumber]) -> Value {
        let pic = &card.pic;
        let state = if pic.branch_state.fork {
            "fork"
        } else if card.merge.branch.deleted || !pic.branch_state.branch_there {
            "deleted"
        } else if used.is_empty() {
            "there"
        } else {
            "used"
        };
        json!({
            "repo": card.repo, "number": card.number, "title": pic.title, "url": self.url, "branch": pic.branch,
            "branchTip": pic.branch_state.branch_tip,
            "author": pic.author, "authorName": card.author_name, "mergedAt": prw_types::clock::stamp(card.since),
            "authorYou": !pic.author.is_empty() && pic.author.eq_ignore_ascii_case(&self.me),
            "mergedBy": (!pic.merged_by.is_empty()).then_some(&pic.merged_by),
            "byYou": !pic.merged_by.is_empty() && pic.merged_by.eq_ignore_ascii_case(&self.me),
            "fork": pic.branch_state.fork, "branchThere": pic.branch_state.branch_there,
            "newCommits": pic.branch_state.later.new_commits, "moreCommits": pic.branch_state.later.more_commits,
            "branchState": state, "usedBy": used,
            "hand": card.hand, "deploys": self.deploys,
            "refused": (state != "deleted" && !card.merge.branch_refused.is_empty()).then_some(&card.merge.branch_refused),
        })
    }
}

pub(crate) fn shown(cards: &[Card], now: i64, keep: i64) -> Vec<&Card> {
    let mut merged: Vec<&Card> = cards
        .iter()
        .filter(|card| {
            keep > 0
                && card.ended
                && card.pic.merged
                && !card.merge.branch.gone
                && now - card.since <= keep
        })
        .collect();
    merged.sort_by_key(|card| -card.since);
    merged
}

pub fn list(cards: &[Card], now: i64, keep: i64, place: impl Fn(&Card) -> Option<Place>) -> Value {
    let used = open_on(cards);
    let merged = shown(cards, now, keep);
    let (mine, others): (Vec<&Card>, Vec<&Card>) = merged.into_iter().partition(|c| c.pic.mine);
    let shown = |list: Vec<&Card>| -> Vec<Value> {
        list.iter()
            .filter_map(|card| {
                let on = used.get(&(card.repo.as_str(), card.pic.branch.as_str()));
                Some(place(card)?.row(card, on.map_or(&[][..], Vec::as_slice)))
            })
            .collect()
    };
    json!({"prs": shown(others), "mine": shown(mine)})
}

#[cfg(test)]
#[path = "tests/merged.rs"]
mod tests;
