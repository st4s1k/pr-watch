use prw_core::log::{self, OrLog};
use prw_core::table::Who;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use serde_json::Value;
use std::sync::Arc;

use crate::claims::{Claims, GiveBack};
use crate::prs::{self, Pr};
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const REFUSED: &str = "own-task-kept";

pub(crate) struct OwnDone<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Registry,
    pub rows: &'a [&'a Value],
    pub now: i64,
}

impl OwnDone<'_> {
    fn ended(&self, conn: &Db) -> Vec<String> {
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

    pub(crate) fn run(&self, conn: &mut Db) -> Vec<String> {
        let reg = Arc::new(self.reg.clone());
        let back = GiveBack {
            run: self.run,
            reg: &reg,
            by: Who::Check,
            now: self.now,
            take: false,
        };
        let mut lines = Vec::new();
        for key in self.ended(conn) {
            match back.key(conn, &key) {
                Ok(line) => {
                    keep::Keep::on(conn)
                        .note_del(REFUSED, &key)
                        .or_log("refused give-back note");
                    log::action(&line);
                    lines.push(line);
                }
                Err(why) => {
                    let why = why.to_string();
                    let said = keep::Keep::on(conn).note_get(REFUSED, &key).ok().flatten();
                    if said.as_deref() != Some(why.as_str()) {
                        keep::Keep::on(conn)
                            .note_put(REFUSED, &key, &why)
                            .or_log("refused give-back note");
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
