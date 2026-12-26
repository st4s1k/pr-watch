use std::fs;
use std::path::PathBuf;

use prw_core::jira::confluence::{self, ConfluencePage, PageAddress};
use prw_core::jira::Fail;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_types::statedir::StateDir;

use crate::Error;

pub const PAGE_FILE: &str = "page.txt";
const NO_LOGIN: &str = "no Jira login saved, sign in at Settings › Accounts";
pub const REFUSED: &str = "saved token refused, give one new token in Settings › Accounts";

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
                "no Jira site: set it in Settings › Accounts".into(),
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
        board: &Result<&dyn TicketBoard, SignedOut>,
    ) -> Result<ConfluencePage, Error> {
        let addr = Self::check_address(raw, jira_site)?;
        board
            .as_ref()
            .map_err(signed_out)?
            .confluence_page(&addr.id)
            .map_err(|fail| explain(&fail))
    }

    pub fn page_dir(&self, page_id: &str) -> Result<PathBuf, Error> {
        if !confluence::is_safe_page_id(page_id) {
            return Err(Error::Refused(format!(
                "invalid Confluence page id: {page_id}"
            )));
        }
        let root = self.state_dir.join("refs").join("confluence");
        let dir = root.join(page_id);
        if dir.parent() != Some(root.as_path()) {
            return Err(Error::Refused(format!(
                "invalid Confluence page id: {page_id}"
            )));
        }
        Ok(dir)
    }

    pub fn save_text(&self, page_id: &str, text: &str) -> Result<(), Error> {
        let target = self.page_dir(page_id)?.join(PAGE_FILE);
        prw_core::safefile::SafeFile::write(&target, text.as_bytes())
            .map_err(|why| Error::Refused(format!("cannot save page: {why}")))
    }

    pub fn read_text(&self, page_id: &str) -> Result<String, Error> {
        let target = self.page_dir(page_id)?.join(PAGE_FILE);
        fs::read_to_string(&target).map_err(|_| {
            Error::Refused("page text not fetched yet; run ticket-workflow read refs sync".into())
        })
    }
}

fn signed_out(out: &SignedOut) -> Error {
    match out {
        SignedOut::NothingSaved => Error::Refused(NO_LOGIN.into()),
        SignedOut::Unread(fail) => explain(fail),
    }
}

fn explain(fail: &Fail) -> Error {
    match fail {
        Fail::Refused(_) => Error::Refused(REFUSED.into()),
        Fail::NoLogin(_) => Error::Refused(NO_LOGIN.into()),
        Fail::Failed {
            status: Some(404), ..
        } => Error::Refused("page not found".into()),
        other => Error::Refused(other.to_string()),
    }
}

#[cfg(test)]
#[path = "tests/refconfluence.rs"]
mod tests;
