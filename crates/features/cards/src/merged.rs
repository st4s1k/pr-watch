use std::collections::HashMap;

use prw_answers::merged::{
    Author, BranchState, DeployChip, LaterCommits, MergedCommit, MergedFacts, MergedSource, Merger,
};

use crate::card::Card;

pub struct Place {
    pub url: String,
    pub me: String,
    pub deploys: Vec<DeployChip>,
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
    fn is_me(&self, login: &str) -> bool {
        !login.is_empty() && login.eq_ignore_ascii_case(&self.me)
    }

    fn row(&self, card: &Card, used: &[prw_types::PrNumber]) -> MergedFacts {
        let pic = &card.pic;
        let state = if pic.branch_state.fork {
            BranchState::Fork
        } else if card.merge.branch.deleted || !pic.branch_state.branch_there {
            BranchState::Deleted
        } else if used.is_empty() {
            BranchState::There
        } else {
            BranchState::Used(used.to_vec())
        };
        let refused = (state != BranchState::Deleted && !card.merge.branch_refused.is_empty())
            .then(|| card.merge.branch_refused.clone());
        let later = &pic.branch_state.later;
        MergedFacts {
            repo: card.repo.clone(),
            number: card.number,
            title: pic.title.clone(),
            url: self.url.clone(),
            branch: pic.branch.clone(),
            branch_tip: pic.branch_state.branch_tip.clone(),
            author: Author {
                login: pic.author.clone(),
                name: card.author_name.clone(),
                you: self.is_me(&pic.author),
            },
            merged_by: (!pic.merged_by.is_empty()).then(|| Merger {
                login: pic.merged_by.clone(),
                you: self.is_me(&pic.merged_by),
            }),
            merged_at: card.since,
            state,
            later: LaterCommits {
                commits: later
                    .new_commits
                    .iter()
                    .map(|commit| MergedCommit {
                        sha: commit.sha.clone(),
                        title: commit.title.clone(),
                    })
                    .collect(),
                more: later.more_commits,
            },
            deploys: self.deploys.clone(),
            hand: card.hand.clone(),
            refused,
        }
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

pub fn list(
    cards: &[Card],
    now: i64,
    keep: i64,
    place: impl Fn(&Card) -> Option<Place>,
) -> MergedSource {
    let used = open_on(cards);
    let merged = shown(cards, now, keep);
    let (mine, others): (Vec<&Card>, Vec<&Card>) = merged.into_iter().partition(|c| c.pic.mine);
    let shown = |list: Vec<&Card>| -> Vec<MergedFacts> {
        list.iter()
            .filter_map(|card| {
                let on = used.get(&(card.repo.as_str(), card.pic.branch.as_str()));
                Some(place(card)?.row(card, on.map_or(&[][..], Vec::as_slice)))
            })
            .collect()
    };
    MergedSource {
        prs: shown(others),
        mine: shown(mine),
    }
}

#[cfg(test)]
#[path = "tests/merged.rs"]
mod tests;
