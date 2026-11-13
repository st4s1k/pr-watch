//! A ticket's checkout goes once the ticket's work is over: its step is finishing, over or done, every PR of it is merged
//! or closed, no session works in the folder and nothing in it is unsaved. Anything else leaves it as it is.
use crate::Error;
use prw_core::config::Settings;
use std::path::Path;

use prw_core::git::Git;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{checkouts, log};
use prw_sessions::record;
use serde_json::Value;

use crate::prs;
use crate::ticket::Ticket;
use crate::work::Work;

const OVER: [&str; 3] = ["finishing", "over", "done"];

/// Removes the checkouts that are due: one line each.
pub fn run(conn: &mut Connection, state_dir: &StateDir, rows: &[&Value]) -> Vec<String> {
    let steps = Ticket::with_steps(conn, rows);
    let prs = prs::by_ticket(conn);
    let live = record::live(conn).unwrap_or_default();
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
        match remove(state_dir, key, &work) {
            Ok(true) => {
                let _ = Work {
                    repo: work.repo.clone(),
                    folder: String::new(),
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

/// Removes `work`'s worktree unless something unsaved is in it: false when it stays.
fn remove(state_dir: &StateDir, key: &str, work: &Work) -> Result<bool, Error> {
    let folder = Path::new(&work.folder);
    if !folder.exists() {
        return Ok(true);
    }
    let git = Git::find().map_err(Error::Git)?;
    let status = git.run(folder, &["status", "--porcelain"])?;
    if !status.trim().is_empty() {
        return Ok(false);
    }
    let watched = Settings::of(state_dir)
        .repo(&work.repo)
        .ok_or_else(|| Error::NotYourRepo(work.repo.to_string()))?;
    checkouts::remove_ticket(&git, state_dir, &watched, key).map_err(Error::Git)?;
    Ok(true)
}
