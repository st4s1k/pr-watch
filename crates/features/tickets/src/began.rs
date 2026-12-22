use std::collections::{HashMap, HashSet};

use prw_core::log;
use prw_core::session::Kind;
use prw_sessions::record::Record;
use prw_store::store::Db;
use serde_json::Value;

use crate::claims::Claims;
use crate::prs::{self, TicketPrs};
use crate::read;
use crate::step::Step;
use crate::ticket::Ticket;

pub(crate) struct Began<'a> {
    conn: &'a Db,
    prs: &'a TicketPrs,
    steps: &'a HashMap<String, Ticket>,
    in_session: HashSet<String>,
}

impl<'a> Began<'a> {
    pub fn read(conn: &'a Db, prs: &'a TicketPrs, steps: &'a HashMap<String, Ticket>) -> Self {
        Self {
            conn,
            prs,
            steps,
            in_session: Self::live_keys(conn),
        }
    }

    fn live_keys(conn: &Db) -> HashSet<String> {
        match Record::live(conn) {
            Ok(live) => live
                .iter()
                .filter(|one| one.kind.on_ticket() || one.kind == Kind::Mine)
                .filter_map(|one| one.key.ticket().map(ToString::to_string))
                .collect(),
            Err(why) => {
                log::action(&format!(
                    "tickets: the sessions could not be read, no ticket counts as started by one: {why}"
                ));
                HashSet::new()
            }
        }
    }

    pub fn keys<'r>(&self, rows: &[&'r Value]) -> HashSet<&'r str> {
        rows.iter()
            .filter(|row| row["mine"] == true && !read::done(row))
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                (row["category"] == read::PROGRESS || self.worked_on(key)).then_some(key)
            })
            .collect()
    }

    fn worked_on(&self, key: &str) -> bool {
        let step = self.steps.get(key).and_then(Ticket::step);
        step.is_some_and(Step::began)
            || prs::open(self.prs.of(key)).is_some()
            || self.in_session.contains(key)
            || Claims::held(self.conn, key).is_some()
    }
}

#[cfg(test)]
#[path = "tests/began.rs"]
mod tests;
