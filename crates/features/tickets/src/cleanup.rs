use crate::{InstructionsError, WorkError};
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use std::path::Path;

use prw_core::git::{Files, Git};
use prw_core::log::OrLog;
use prw_core::{log, GitError, HostError};
use prw_sessions::record::Record;
use prw_store::checkouts;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::Value;

use crate::prs::Pr;
use crate::ticket::Ticket;
use crate::work::Work;

const OVER: [&str; 6] = [
    "finishing",
    "local",
    "moving_jira",
    "your_call",
    "over",
    "done",
];

pub struct Cleanup<'a> {
    pub state_dir: &'a StateDir,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
}

impl Cleanup<'_> {
    #[cfg(test)]
    pub fn run(&self, conn: &mut Db, rows: &[&Value]) -> Vec<String> {
        self.run_on(conn, &prw_pr::pictureshelf::PictureShelf::new(), rows)
    }

    pub fn run_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        rows: &[&Value],
    ) -> Vec<String> {
        let live = match Record::live(conn) {
            Ok(live) => live,
            Err(why) => {
                let line = format!("checkouts stay: the sessions could not be read: {why}");
                log::action(&line);
                return vec![line];
            }
        };
        let steps = Ticket::with_steps(conn, rows);
        let prs = Pr::by_ticket_on(conn, shelf);
        let mut lines = Vec::new();
        for (key, ticket) in &steps {
            let Some(work) = Work::of(conn, key).filter(|work| !work.folder.is_empty()) else {
                continue;
            };
            let ended = prs
                .get(key)
                .is_some_and(|prs| !prs.is_empty() && prs.iter().all(|pr| !pr.open()));
            let busy = live.iter().any(|one| one.folder == work.folder);
            if !OVER.contains(&ticket.id()) || !ended || busy {
                continue;
            }
            match self.remove(key, &work) {
                Ok(true) => {
                    Work {
                        repo: work.repo.clone(),
                        folder: String::new(),
                        branch: work.branch.clone(),
                    }
                    .keep(conn, key)
                    .or_log("clear work folder");
                    let line = format!("{key}: its checkout in {} is removed", work.repo);
                    log::action(&line);
                    lines.push(line);
                }
                Ok(false) => {}
                Err(why) => lines.push(format!("{key}: its checkout stays: {why}")),
            }
        }
        lines
    }

    fn remove(&self, key: &str, work: &Work) -> Result<bool, WorkError> {
        let folder = Path::new(&work.folder);
        if !folder.exists() {
            return Ok(true);
        }
        let git = self.git.ok_or(GitError::NoGit)?;
        if !git.files(folder, Files::Changed)?.is_empty() {
            return Ok(false);
        }
        let watched = work
            .repo
            .parse()
            .ok()
            .and_then(|name| Settings::of(self.state_dir).repo(&name))
            .ok_or_else(|| InstructionsError::NotYourRepo(work.repo.clone()))?;
        let branches = self.branches.ok_or(HostError::NoProgram)?;
        let (ticket, _) =
            TicketKey::parse_unit(key).map_err(|err| WorkError::Stored(err.to_string()))?;
        checkouts::Checkouts::new(self.state_dir, git, branches)
            .remove_ticket(&watched, &ticket)?;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/cleanup.rs"]
mod tests;
