use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_errors::Report;
use prw_sessions::end::End;
use prw_store::door::{self, Moved};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};

use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::prs::Pr;
use crate::ticket::Ticket;

const LATE_KIND: &str = "finish late";
const LATE_STALE: i64 = clock::DAY;
const LATE_BY: Who = Who::Check;

fn due(since: i64, now: i64, limit: i64, reported: Option<i64>) -> bool {
    let waited = uncounted::awake(since, now);
    (limit..=limit + LATE_STALE).contains(&waited) && reported != Some(since)
}

pub(crate) struct FinishLate<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub jira: Option<&'a dyn TicketBoard>,
    pub now: i64,
}

impl FinishLate<'_> {
    fn reported(conn: &Db, key: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(LATE_KIND, key)
            .ok()
            .flatten()?
            .parse()
            .ok()
    }

    fn report_late(&self, conn: &mut Db, key: &str, since: i64, limit: i64) -> String {
        let number = Pr::merged_number(conn, key);
        let what =
            format!("{key}: its session did not finish the delivery after PR #{number} merged");
        let mut error = Report::new(&format!("finish-late:{key}"), "error", &what);
        error.detail = Some(format!(
            "It did not say `step {key} done` within {} hours of the merge.",
            limit / 3600
        ));
        error.send(self.state_dir);
        keep::Keep::on(conn)
            .note_put(LATE_KIND, key, &since.to_string())
            .or_log("late note");
        log::action(&what);
        what
    }

    pub(crate) fn run(&self, reg: &Registry, conn: &mut Db) -> Vec<String> {
        let Self {
            state_dir,
            sessions,
            programs,
            jira,
            now,
        } = *self;
        let mut lines = Vec::new();
        let Some(finishing) = reg.table(TABLE).and_then(|step| step.state("finishing")) else {
            return lines;
        };
        if !Ticket::finishes(state_dir) {
            return lines;
        }
        let settings = Settings::of(state_dir);
        let limit = i64::from(finishing.minutes(&settings).unwrap_or(0)) * 60;
        for one in door::KeyState::list(conn, reg, None).unwrap_or_default() {
            let Some(since) = clock::parse(&one.since)
                .filter(|_| one.tbl == "step" && one.state == "finishing" && !one.parked)
            else {
                continue;
            };
            let ticket = Ticket::of(conn, &one.key);
            let why = if !ticket.told(conn, state_dir) {
                "no session of PR Watch's is on it"
            } else if finishing.overdue(since, now, &settings) {
                if due(since, now, limit, Self::reported(conn, &one.key)) {
                    lines.push(self.report_late(conn, &one.key, since, limit));
                }
                for session in ticket.sessions(conn) {
                    if let Err(why) =
                        End::of(state_dir, sessions, programs, jira).close(conn, &session)
                    {
                        lines.push(format!(
                            "{}: session {} did not end: {why}",
                            one.key, session.id
                        ));
                    }
                }
                "its session did not finish the delivery"
            } else {
                continue;
            };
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
