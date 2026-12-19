use prw_types::failure::{refused, Failure};
use prw_types::{CommitSha, PrNumber};

pub struct SquashedPick {
    pub number: PrNumber,
    pub head: CommitSha,
    pub default: String,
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

    pub fn squashed_pick(
        merged: &[(PrNumber, CommitSha)],
        own: PrNumber,
        default: &str,
        is_in_pr: impl Fn(&CommitSha) -> bool,
        is_in_main: impl Fn(&CommitSha) -> bool,
    ) -> Option<SquashedPick> {
        merged
            .iter()
            .filter(|(number, _)| *number != own)
            .find(|(_, head)| is_in_pr(head) && !is_in_main(head))
            .map(|(number, head)| SquashedPick {
                number: *number,
                head: head.clone(),
                default: default.into(),
            })
    }

    pub fn squash_seen_key(head: &str, resolved_main: Option<&CommitSha>) -> String {
        format!(
            "{head} {}",
            resolved_main.map_or_else(String::new, ToString::to_string)
        )
    }
}

#[cfg(test)]
#[path = "tests/retarget.rs"]
mod tests;
