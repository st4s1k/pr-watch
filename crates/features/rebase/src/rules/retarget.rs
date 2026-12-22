use std::collections::HashMap;

use prw_push::rebasedfrom::RebasedFrom;
use prw_types::failure::{refused, Failure};
use prw_types::{CommitSha, PrNumber};

pub struct MergedPr {
    pub number: PrNumber,
    pub last_head: CommitSha,
    pub old_heads: Vec<String>,
}

impl MergedPr {
    pub fn stood_on(&self, holds: impl Fn(&str) -> bool) -> Option<&str> {
        let last = self.last_head.as_str();
        if holds(last) {
            return Some(last);
        }
        RebasedFrom::stood_on(&self.old_heads, holds)
    }
}

pub struct SquashedPick<'m> {
    pub merged: &'m MergedPr,
    pub stands_on: &'m str,
}

pub struct RetargetRule;

impl RetargetRule {
    pub fn should_check_stranded(base: &str, default: &str) -> bool {
        !base.is_empty() && base != default
    }

    pub fn decide_stranded_merged(
        key: &str,
        base: &str,
        number: PrNumber,
        login_confirmed: bool,
    ) -> Result<(), Failure> {
        if !login_confirmed {
            return Err(refused(format!(
                "{key}: #{number} merged, but GitHub token does not post as you: its base stays {base}"
            )));
        }
        Ok(())
    }

    pub fn squashed_pick<'m>(
        merged: &'m [MergedPr],
        own: PrNumber,
        not_in_main: &[CommitSha],
    ) -> Option<SquashedPick<'m>> {
        let depths: HashMap<&str, usize> = not_in_main
            .iter()
            .enumerate()
            .map(|(depth, commit)| (commit.as_str(), depth))
            .collect();
        merged
            .iter()
            .filter(|one| one.number != own)
            .filter_map(|merged| {
                let stands_on = merged.stood_on(|head| depths.contains_key(head))?;
                Some(SquashedPick { merged, stands_on })
            })
            .min_by_key(|pick| depths.get(pick.stands_on))
    }

    pub fn squash_seen_key(head: &str, resolved_main: Option<&CommitSha>) -> String {
        format!(
            "last and old heads in {head} over {}",
            resolved_main.map_or_else(String::new, ToString::to_string)
        )
    }
}

#[cfg(test)]
#[path = "tests/retarget.rs"]
mod tests;
