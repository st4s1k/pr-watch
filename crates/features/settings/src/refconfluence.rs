use std::fs;
use std::path::PathBuf;

use prw_core::jira::confluence::{self, ConfluencePage, PageAddress};
use prw_core::jira::Fail;
use prw_core::ticketboard::TicketBoard;
use prw_types::statedir::StateDir;

use crate::Error;

pub const PAGE_FILE: &str = "page.txt";
pub const REFUSED: &str = "saved token refused, give one new token in Settings › Jira";

pub struct RefConfluence<'a> {
    state_dir: &'a StateDir,
}

impl<'a> RefConfluence<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub fn check_address(raw: &str, jira_site: &str) -> Result<PageAddress, Error> {
        let addr = confluence::parse_address(raw).map_err(|why| Error::Refused(why.to_string()))?;
        let site = jira_site.trim().trim_end_matches('/');
        if site.is_empty() {
            return Err(Error::Refused(
                "no Jira site: set it in Settings › Jira".into(),
            ));
        }
        if !addr.site.eq_ignore_ascii_case(site) {
            return Err(Error::Refused(format!("not on your Jira site ({site})")));
        }
        Ok(addr)
    }

    pub fn fetch(
        raw: &str,
        jira_site: &str,
        board: Option<&dyn TicketBoard>,
    ) -> Result<ConfluencePage, Error> {
        let addr = Self::check_address(raw, jira_site)?;
        let board = board.ok_or_else(|| {
            Error::Refused("no Jira login saved, sign in at Settings › Jira".into())
        })?;
        board.confluence_page(&addr.id).map_err(explain)
    }

    pub fn page_dir(&self, page_id: &str) -> PathBuf {
        self.state_dir.join("refs").join("confluence").join(page_id)
    }

    pub fn save_text(&self, page_id: &str, text: &str) -> Result<(), Error> {
        let dir = self.page_dir(page_id);
        fs::create_dir_all(&dir)
            .map_err(|why| Error::Refused(format!("cannot save page: {why}")))?;
        let temp = dir.join(format!("{PAGE_FILE}.tmp"));
        let target = dir.join(PAGE_FILE);
        fs::write(&temp, text)
            .and_then(|()| fs::rename(&temp, &target))
            .map_err(|why| Error::Refused(format!("cannot save page: {why}")))
    }

    pub fn read_text(&self, page_id: &str) -> Result<String, Error> {
        let target = self.page_dir(page_id).join(PAGE_FILE);
        fs::read_to_string(&target).map_err(|_| {
            Error::Refused("page text not fetched yet; run ticket-workflow read refs sync".into())
        })
    }
}

fn explain(fail: Fail) -> Error {
    match fail {
        Fail::Refused(_) => Error::Refused(REFUSED.into()),
        Fail::NoLogin(_) => {
            Error::Refused("no Jira login saved, sign in at Settings › Jira".into())
        }
        Fail::Failed {
            status: Some(404), ..
        } => Error::Refused("page not found".into()),
        other => Error::Refused(other.to_string()),
    }
}

#[cfg(test)]
#[path = "tests/refconfluence.rs"]
mod tests;
