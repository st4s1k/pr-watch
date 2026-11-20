//! An own task ends by itself. A session handed the ticket back with `prw yield` because it had nothing to code; an
//! open PR of yours on it says code was written after all. At a check the app gives such a ticket back, the move of
//! `prw unclaim-ticket`: its own claim goes and its step goes from Not yours to PR open, so the PR runs as any PR of
//! yours. A plain claim, an own task with no open PR of yours, and a claim on its story stay.

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_core::{keep, log};
use serde_json::Value;

use crate::claims::{Claims, GiveBack};
use crate::prs::{self, Pr};
use crate::ticket::Ticket;

/// The note of the refusal last logged for a ticket (key: the ticket), so each refusal is logged once.
const REFUSED: &str = "own-task-kept";

/// The check's look at the own tasks among the tickets of its read.
pub(crate) struct OwnDone<'a> {
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub rows: &'a [&'a Value],
    pub now: i64,
}

impl OwnDone<'_> {
    /// The own tasks at Not yours that have an open PR of yours.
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

    /// The check's turn: each own task with an open PR of yours is given back. One `unclaim` would refuse stays, and
    /// its refusal is logged once.
    pub(crate) fn run(&self, conn: &mut Connection) -> Vec<String> {
        let back = GiveBack {
            state_dir: self.state_dir,
            reg: self.reg,
            by: Who::Check,
            now: self.now,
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
