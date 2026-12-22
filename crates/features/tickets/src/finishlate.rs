use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::{StateDef, Who};
use prw_errors::Report;
use prw_sessions::end::End;
use prw_sessions::record::Record;
use prw_store::door::{self, Moved};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};

use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::prs::Pr;
use crate::rules::finishlate::{FinishCheck, LateOutcome, LATE_KIND};
use crate::ticket::Ticket;
use crate::Error;

const LATE_BY: Who = Who::Check;

struct Late {
    why: &'static str,
    unreported: bool,
    live: Vec<Record>,
}

pub(crate) struct FinishLate<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub now: i64,
}

impl FinishLate<'_> {
    fn reported(conn: &Db, key: &str) -> Result<Option<i64>, Error> {
        let note = keep::Keep::on(conn)
            .note_get(LATE_KIND, key)
            .map_err(|why| Error::Stored(format!("its late note could not be read: {why}")))?;
        Ok(note.and_then(|since| since.parse().ok()))
    }

    fn late(
        &self,
        conn: &Db,
        ticket: &Ticket,
        finishing: &StateDef,
        since: i64,
        limit: i64,
    ) -> Result<Option<Late>, Error> {
        let told = ticket.told(conn, self.state_dir)?;
        let settings = Settings::of(self.state_dir);
        let overdue = told && finishing.overdue(since, self.now, &settings);
        let (why, unreported) = match FinishCheck::decide(told, overdue) {
            LateOutcome::KeepWaiting => return Ok(None),
            LateOutcome::Untold(why) => (why, false),
            LateOutcome::Overdue(why) => {
                let awake = uncounted::awake(since, self.now);
                let reported = Self::reported(conn, ticket.key())?;
                (why, FinishCheck::due(awake, since, limit, reported))
            }
        };
        Ok(Some(Late {
            why,
            unreported,
            live: ticket.sessions(conn)?,
        }))
    }

    fn report_late(&self, conn: &mut Db, key: &str, since: i64, limit: i64) -> String {
        let number = Pr::merged_number(conn, key);
        let what = FinishCheck::report_what(key, &number);
        let mut error = Report::new(&format!("finish-late:{key}"), "error", &what);
        error.detail = Some(FinishCheck::report_detail(key, limit));
        error.send(self.state_dir);
        keep::Keep::on(conn)
            .note_put(LATE_KIND, key, &since.to_string())
            .or_log("late note");
        log::action(&what);
        what
    }

    pub(crate) fn limit(reg: &Registry, state_dir: &StateDir) -> i64 {
        let minutes = reg
            .table(TABLE)
            .and_then(|step| step.state("finishing"))
            .and_then(|finishing| finishing.minutes(&Settings::of(state_dir)));
        i64::from(minutes.unwrap_or(0)) * 60
    }

    pub(crate) fn run(&self, reg: &Registry, conn: &mut Db) -> Vec<String> {
        let Self {
            state_dir,
            sessions,
            programs,
            now,
        } = *self;
        let mut lines = Vec::new();
        let Some(finishing) = reg.table(TABLE).and_then(|step| step.state("finishing")) else {
            return lines;
        };
        if !Ticket::finishes(state_dir) {
            return lines;
        }
        let limit = Self::limit(reg, state_dir);
        for one in door::KeyState::list(conn, reg, None).unwrap_or_default() {
            let Some(since) = clock::parse(&one.since)
                .filter(|_| one.tbl == "step" && one.state == "finishing" && !one.parked)
            else {
                continue;
            };
            let ticket = Ticket::of(conn, &one.key);
            let Late {
                why,
                unreported,
                live,
            } = match self.late(conn, &ticket, finishing, since, limit) {
                Ok(Some(late)) => late,
                Ok(None) => continue,
                Err(why) => {
                    lines.push(format!("{}: not moved to over: {why}", one.key));
                    continue;
                }
            };
            if unreported {
                lines.push(self.report_late(conn, &one.key, since, limit));
            }
            for session in live {
                if let Err(why) = End::of(state_dir, sessions, programs).close(conn, &session) {
                    lines.push(format!(
                        "{}: session {} did not end: {why}",
                        one.key, session.id
                    ));
                }
            }
            match ticket.advance(conn, reg, StepEvent::Late, why, LATE_BY, now) {
                Ok(Moved::Moved { from, to, .. }) => {
                    let line = format!("{}: {from} → {to}: {why}", one.key);
                    log::action(&line);
                    lines.push(line);
                }
                Ok(Moved::Same { .. }) => {}
                Err(line) => lines.push(format!("{}: not moved to over: {line}", one.key)),
            }
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/finishlate.rs"]
mod tests;
