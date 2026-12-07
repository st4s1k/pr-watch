use prw_core::branches::Branches;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::prreads::PrReads;
use prw_core::sessions::Sessions;
use prw_core::table::{Registry, Who};
use prw_core::ticketboard::TicketBoard;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::claims::{Claims, GiveBack};
use crate::prs::{self, Pr};
use crate::ticket::Ticket;

const REFUSED: &str = "own-task-kept";

pub(crate) struct OwnDone<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn Branches>,
    pub reads: Option<&'a dyn PrReads>,
    pub reg: &'a Registry,
    pub rows: &'a [&'a Value],
    pub now: i64,
}

impl OwnDone<'_> {
    fn ended(&self, conn: &Connection) -> Vec<String> {
        let steps = Ticket::with_steps(conn, self.rows);
        let prs = Pr::by_ticket(conn);
        self.rows
            .iter()
            .filter(|row| row["mine"] == true)
            .filter_map(|row| row["key"].as_str())
            .filter(|key| steps.get(*key).is_some_and(|one| one.id() == "not_yours"))
            .filter(|key| prs.get(*key).is_some_and(|of| prs::open(of).is_some()))
            .filter(|key| Claims::own_task(conn, key).is_some())
            .map(String::from)
            .collect()
    }

    pub(crate) fn run(&self, conn: &mut Connection) -> Vec<String> {
        let back = GiveBack {
            state_dir: self.state_dir,
            sessions: self.sessions,
            programs: self.programs,
            claude: self.claude,
            notifier: self.notifier,
            jira: self.jira,
            git: self.git,
            branches: self.branches,
            reads: self.reads,
            reg: self.reg,
            by: Who::Check,
            now: self.now,
            take: false,
        };
        let mut lines = Vec::new();
        for key in self.ended(conn) {
            match back.key(conn, &key) {
                Ok(line) => {
                    let _ = keep::Keep::on(conn).note_del(REFUSED, &key);
                    log::action(&line);
                    lines.push(line);
                }
                Err(why) => {
                    let why = why.to_string();
                    let said = keep::Keep::on(conn).note_get(REFUSED, &key).ok().flatten();
                    if said.as_deref() != Some(why.as_str()) {
                        let _ = keep::Keep::on(conn).note_put(REFUSED, &key, &why);
                        log::action(&format!("{key}: stays your own task: {why}"));
                    }
                }
            }
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/owndone.rs"]
mod tests;
