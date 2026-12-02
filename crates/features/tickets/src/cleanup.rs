use crate::{InstructionsError, WorkError};
use prw_core::config::Settings;
use std::path::Path;

use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{checkouts, log};
use prw_sessions::record::Record;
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
}

impl Cleanup<'_> {
    pub fn run(&self, conn: &mut Connection, rows: &[&Value]) -> Vec<String> {
        let steps = Ticket::with_steps(conn, rows);
        let prs = Pr::by_ticket(conn);
        let live = Record::live(conn).unwrap_or_default();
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
                    let _ = Work {
                        repo: work.repo.clone(),
                        folder: String::new(),
                        branch: work.branch.clone(),
                    }
                    .keep(conn, key);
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
        let git = GitCli::find()?;
        let status = git.run(folder, &["status", "--porcelain"])?;
        if !status.trim().is_empty() {
            return Ok(false);
        }
        let watched = Settings::of(self.state_dir)
            .repo(&work.repo)
            .ok_or_else(|| InstructionsError::NotYourRepo(work.repo.clone()))?;
        let github = Github::find()?;
        checkouts::Checkouts::new(self.state_dir, &git, &github).remove_ticket(&watched, key)?;
        Ok(true)
    }
}
