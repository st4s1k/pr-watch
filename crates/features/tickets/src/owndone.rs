use prw_core::log::{self, OrLog};
use prw_core::table::Who;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use serde_json::Value;
use std::sync::Arc;

use crate::claims::{Claims, GiveBack};
use crate::prs::{self, Pr};
use crate::rules::owndone::{OwnClaim, OwnDoneNote, OwnDonePlan, OwnDoneRow};
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::unread::Unread;

const REFUSED: &str = "own-task-kept";

pub(crate) struct OwnDone<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Registry,
    pub rows: &'a [&'a Value],
    pub now: i64,
}

impl OwnDone<'_> {
    fn ended(
        &self,
        conn: &Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Result<Vec<String>, Unread> {
        let steps = Ticket::with_steps(conn, self.rows);
        let prs = Pr::by_ticket_checked_on(conn, shelf).map_err(Unread::PullRequests)?;
        let snapshots: Vec<OwnDoneRow<'_>> = self
            .rows
            .iter()
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                Some(OwnDoneRow {
                    key,
                    mine: row["mine"] == true,
                    not_yours: steps.get(key).is_some_and(|one| one.id() == "not_yours"),
                    has_open_pr: prs.get(key).is_some_and(|of| prs::open(of).is_some()),
                    claim: if Claims::own_task(conn, key).is_some() {
                        OwnClaim::OwnTask
                    } else {
                        OwnClaim::Other
                    },
                })
            })
            .collect();
        Ok(OwnDonePlan::ended(&snapshots))
    }

    #[cfg(test)]
    pub(crate) fn run(&self, conn: &mut Db) -> Vec<String> {
        self.run_on(conn, &prw_pr::pictureshelf::PictureShelf::new())
    }

    pub(crate) fn run_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let Some(ended) = Unread::or_waits(self.ended(conn, shelf), "giving back your own tasks")
        else {
            return Vec::new();
        };
        let reg = Arc::new(self.reg.clone());
        let back = GiveBack {
            run: self.run,
            reg: &reg,
            by: Who::Check,
            now: self.now,
            take: false,
        };
        let mut lines = Vec::new();
        for key in ended {
            let outcome = back.key(conn, &key);
            let (ok, err) = match &outcome {
                Ok(_) => (true, String::new()),
                Err(why) => (false, why.to_string()),
            };
            let prev = keep::Keep::on(conn).note_get(REFUSED, &key).ok().flatten();
            match OwnDonePlan::on_outcome(&key, ok, &err, prev.as_deref()) {
                OwnDoneNote::Clear => {
                    keep::Keep::on(conn)
                        .note_del(REFUSED, &key)
                        .or_log("refused give-back note");
                    if let Ok(line) = outcome {
                        log::action(&line);
                        lines.push(line);
                    }
                }
                OwnDoneNote::KeepAndLog(log_line) => {
                    keep::Keep::on(conn)
                        .note_put(REFUSED, &key, &err)
                        .or_log("refused give-back note");
                    log::action(&log_line);
                }
                OwnDoneNote::Unchanged => {}
            }
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/owndone.rs"]
mod tests;
