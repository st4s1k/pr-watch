use prw_core::log::OrLog;
use prw_sessions::lane::{Direct, Lane};
use prw_store::keep::Keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde_json::Value;

use crate::rules::owedplan::{OwedPlan, OwedPlanNext, NOTE, NOT_TRIED};
use crate::step::Step;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::unread::Unread;
use crate::Error;

pub(crate) struct OwedPlans<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Registry,
    pub now: i64,
}

impl OwedPlans<'_> {
    pub(crate) fn owe(conn: &Db, key: &str) -> Result<(), Failure> {
        Self::keep(conn, key, NOT_TRIED)
    }

    fn keep(conn: &Db, key: &str, failed_at: i64) -> Result<(), Failure> {
        Keep::on(conn).note_put(NOTE, key, &failed_at.to_string())
    }

    fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        Keep::on(conn).note_del(NOTE, key)
    }

    pub(crate) fn waits(conn: &Db, ticket: &Ticket) -> bool {
        ticket.step() == Some(Step::Plan)
            && Keep::on(conn)
                .note_get(NOTE, ticket.key())
                .is_ok_and(|note| note.is_some())
            && ticket.has_no_session(conn)
    }

    pub(crate) fn all(&self, conn: &mut Db, rows: &[&Value]) -> Vec<String> {
        let owed = match Keep::on(conn).notes(NOTE) {
            Ok(owed) => owed,
            Err(why) => return vec![Unread::OwedPlans(why).line("none is started")],
        };
        owed.iter()
            .filter_map(|(key, failed_at)| self.one(conn, rows, key, failed_at.parse().ok()))
            .collect()
    }

    fn one(
        &self,
        conn: &mut Db,
        rows: &[&Value],
        key: &str,
        failed_at: Option<i64>,
    ) -> Option<String> {
        let ticket = Ticket::of(conn, key);
        let live = match ticket.sessions(conn) {
            Ok(live) => live,
            Err(why) => return Some(format!("{key}: its plan waits: {why}")),
        };
        let row = rows
            .iter()
            .find(|row| row["key"] == key && row["mine"] == true);
        let next = OwedPlan {
            at_plan: ticket.step() == Some(Step::Plan),
            session_live: !live.is_empty(),
            yours: row.is_some(),
            failed_at,
            now: self.now,
        }
        .next();
        match (next, row) {
            (OwedPlanNext::Begin, Some(row)) => Some(self.begin(conn, key, row)),
            (OwedPlanNext::Drop, _) => {
                Self::clear(conn, key).or_log("owed plan note");
                None
            }
            (OwedPlanNext::Wait, _) | (OwedPlanNext::Begin, None) => None,
        }
    }

    pub(crate) fn begin(&self, conn: &mut Db, key: &str, row: &Value) -> String {
        self.begin_in(&Direct::on(conn), key, row)
            .unwrap_or_else(|why| format!("{key}: its plan did not start: {why}"))
    }

    pub(crate) fn begin_in(
        &self,
        lane: &impl Lane,
        key: &str,
        row: &Value,
    ) -> Result<String, Error> {
        let begun = self.run.begin_plan_in(lane, key, row);
        if let Err(why) = &begun {
            if let Some(held) = why.gate_hold().cloned() {
                let (own, reg, now) = (key.to_string(), self.reg.clone(), self.now);
                let said = prw_sessions::Held::row_words(held.until, now);
                lane.write(move |conn| {
                    Self::clear(conn, &own).or_log("owed plan note");
                    Ticket::of(conn, &own)
                        .hold_for_gate(conn, &reg, Step::Plan, &held, now)
                        .or_log("hold ticket for gate");
                })
                .or_log("hold ticket for gate");
                return Ok(format!("{key}: {said}"));
            }
        }
        self.settle_in(lane, key, begun.is_ok())
            .or_log("owed plan note");
        begun
    }

    fn settle_in(&self, lane: &impl Lane, key: &str, begun: bool) -> Result<(), Error> {
        let (own, now) = (key.to_string(), self.now);
        lane.write(move |conn| {
            if begun {
                Self::clear(conn, &own)
            } else {
                Self::keep(conn, &own, now)
            }
        })??;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/owedplan.rs"]
mod tests;
