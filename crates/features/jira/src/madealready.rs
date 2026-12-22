use prw_core::jira::ticket::Ticket;
use prw_core::jira::Fail;
use prw_core::ticketboard::TicketBoard;
use prw_types::TicketKey;

use crate::issue;

pub(crate) const JUST_NOW: u64 = 10;
const CLOCKS_APART: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookBack {
    JustNow,
    ToPress { pressed: i64, now: i64 },
}

impl LookBack {
    fn minutes(self) -> u64 {
        match self {
            Self::JustNow => JUST_NOW,
            Self::ToPress { pressed, now } => {
                let since = u64::try_from(now.saturating_sub(pressed)).unwrap_or(0);
                since.div_ceil(60) + JUST_NOW
            }
        }
    }

    fn covers(self, ticket: &Ticket) -> Result<bool, Fail> {
        let Self::ToPress { pressed, .. } = self else {
            return Ok(true);
        };
        let made = issue::time(&ticket.created).ok_or_else(|| Fail::Failed {
            status: None,
            line: format!("no creation time for {}", ticket.key),
        })?;
        Ok(made >= pressed - CLOCKS_APART)
    }
}

pub struct MadeAlready<'a> {
    board: &'a dyn TicketBoard,
}

impl<'a> MadeAlready<'a> {
    pub fn new(board: &'a dyn TicketBoard) -> Self {
        MadeAlready { board }
    }

    pub fn find(
        &self,
        project: &str,
        parent: Option<&TicketKey>,
        summary: &str,
        look: LookBack,
    ) -> Result<Option<TicketKey>, Fail> {
        let found = self
            .board
            .recent_created(project, parent.cloned(), look.minutes())?;
        let same = found.into_iter().filter(|one| {
            one.summary == summary
                && parent.is_none_or(|key| one.parent.as_ref().is_none_or(|got| &got.key == key))
        });
        for one in same {
            if look.covers(&one)? {
                return Ok(Some(one.key));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
#[path = "tests/madealready.rs"]
mod tests;
