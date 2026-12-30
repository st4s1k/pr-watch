use prw_core::table::Who;
use prw_types::prkey::PrNumber;
use prw_types::TicketKey;

pub struct ReachRow<'a> {
    pub key: &'a str,
    pub parent: Option<&'a str>,
    pub mine: bool,
}

pub struct ReachPlan;

impl ReachPlan {
    pub fn reach(rows: &[ReachRow<'_>], key: &str) -> Vec<String> {
        let mut keys = vec![key.to_string()];
        keys.extend(
            rows.iter()
                .filter(|row| row.parent == Some(key) && row.mine)
                .map(|row| row.key.to_string()),
        );
        keys
    }

    pub fn has_children(rows: &[ReachRow<'_>], key: &str) -> bool {
        rows.iter().any(|row| row.parent == Some(key))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum OwnErr {
    BadKey,
    EmptyWhy,
    IsStory,
}

pub struct OwnGuard;

impl OwnGuard {
    pub fn validate_input(key: &str, why: &str) -> Result<(), OwnErr> {
        if key.parse::<TicketKey>().is_err() {
            return Err(OwnErr::BadKey);
        }
        if why.trim().is_empty() {
            return Err(OwnErr::EmptyWhy);
        }
        Ok(())
    }

    pub fn validate_story(has_children: bool) -> Result<(), OwnErr> {
        if has_children {
            Err(OwnErr::IsStory)
        } else {
            Ok(())
        }
    }

    pub fn reply(key: &str, claim_reply: &str) -> String {
        if claim_reply.contains("claimed already") {
            claim_reply.to_string()
        } else {
            format!("{key}: your own task. PR Watch starts nothing on it; this session ends now.")
        }
    }
}

pub enum ClaimRow<'a> {
    Held {
        key: &'a str,
        named: String,
        since: String,
        state: &'static str,
        own: Option<&'a str>,
    },
    Unreadable {
        key: &'a str,
    },
}

pub struct ClaimList;

impl ClaimList {
    pub fn state_word(has_live: bool, has_any_record: bool) -> &'static str {
        if has_live {
            "live"
        } else if has_any_record {
            "ended"
        } else {
            "no session"
        }
    }

    pub fn format_all(rows: &[ClaimRow<'_>]) -> String {
        if rows.is_empty() {
            return "Nothing is claimed. PR Watch may work on every ticket of yours.\n".into();
        }
        rows.iter().map(Self::format_one).collect()
    }

    fn format_one(row: &ClaimRow<'_>) -> String {
        match row {
            ClaimRow::Held {
                key,
                named,
                since,
                state,
                own,
            } => {
                let mut line = format!("{key}  {named}  since {since}  {state}");
                if let Some(why) = own {
                    line.push_str("  yielded: ");
                    line.push_str(why);
                }
                line.push('\n');
                line
            }
            ClaimRow::Unreadable { key } => format!(
                "{key}  its claim cannot be read  free it: ticket-workflow unclaim-ticket {key}\n"
            ),
        }
    }
}

pub struct ClaimMessage;

impl ClaimMessage {
    pub fn claimed_why(key: &str) -> String {
        format!("you claimed {key}")
    }

    pub fn claim_why(key: &str, own_why: Option<&str>) -> String {
        match own_why {
            Some(why) => format!("{key} is your own task: {why}"),
            None => Self::claimed_why(key),
        }
    }

    pub fn already_claimed(key: &str, by: &str, at: &str) -> String {
        format!("{key}: claimed already, by {by} since {at}.")
    }

    pub fn claimed_ok(key: &str) -> String {
        format!(
            "{key}: claimed. PR Watch starts nothing on it; its own session on it stops before its next step."
        )
    }

    pub fn take_message(key: &str, open_pr_numbers: &[PrNumber]) -> String {
        let prs: Vec<String> = open_pr_numbers.iter().map(|n| format!("#{n}")).collect();
        if prs.is_empty() {
            format!(
                "PR Watch claimed {key} back. PR Watch plans it again. \
                 Run `ticket-workflow claim-ticket {key}` to take it back."
            )
        } else {
            let list = prs.join(", ");
            format!(
                "PR Watch claimed {key} ({list}) back. PR Watch looks after \
                 {list} again and refuses your PR commands. Run `ticket-workflow claim-ticket {key}` to take it back."
            )
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum HandStep {
    PrOpened(String),
    BackOnIt(String),
    Skip,
}

pub struct GiveBackPlan;

impl GiveBackPlan {
    pub fn ended_refusal(key: &str, at_not_yours: bool, all_ended: bool) -> Option<String> {
        (at_not_yours && all_ended).then(|| {
            format!(
                "{key}: its PRs all merged or closed. It stays Not yours until Jira shows Done."
            )
        })
    }

    pub fn hand_step(
        key: &str,
        open_pr_number: Option<PrNumber>,
        ended: bool,
        by: Who<'_>,
    ) -> HandStep {
        if let Some(number) = open_pr_number {
            let why = if by == Who::Check {
                format!("a PR of yours opened: #{number}")
            } else {
                format!("you gave {key} back")
            };
            return HandStep::PrOpened(why);
        }
        if ended {
            return HandStep::Skip;
        }
        HandStep::BackOnIt(format!("you let {key} go"))
    }

    pub fn reply(key: &str, kept_prs: &[String]) -> String {
        if kept_prs.is_empty() {
            format!("{key}: let go. PR Watch may start on it again.")
        } else {
            format!(
                "{key}: given back. PR Watch looks after {}.",
                kept_prs.join(", ")
            )
        }
    }
}

#[cfg(test)]
#[path = "tests/claims.rs"]
mod tests;
