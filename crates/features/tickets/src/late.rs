//! A ticket at finishing that nobody finishes goes to Over (the step table's `late`, by the check). Its session is
//! told once to finish (finish.rs) and has `LIMIT` to say `step <KEY> done`. After that, one record in Errors (once
//! per stay at finishing; none for a stay older than `LIMIT` plus a day, which was before PR Watch looked), the
//! ticket's session ends and the step is over. With no plan or build session on the ticket nobody was told
//! (`Ticket::told`): the step is over at once, with no record. With Finish in Jira off the rule does nothing: Jira's
//! own Done ends the step. No timer: the step's stamp is the clock.

use prw_core::door::Moved;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_core::{clock, door, keep, log};
use prw_errors::Report;
use prw_sessions::end;

use crate::event::StepEvent;
use crate::finish::{finishes, merged_number};
use crate::ticket::Ticket;

const KIND: &str = "finish late";
const LIMIT: i64 = 2 * 3600;
const STALE: i64 = clock::DAY;
const BY: Who = Who::Check;

/// Whether the stay at finishing since `since` is late at `now` and not reported yet (`reported`: the `since` of the
/// stay that was).
fn due(since: i64, now: i64, reported: Option<i64>) -> bool {
    let waited = now - since;
    (LIMIT..=LIMIT + STALE).contains(&waited) && reported != Some(since)
}

fn reported(conn: &Connection, key: &str) -> Option<i64> {
    keep::note_get(conn, KIND, key).ok().flatten()?.parse().ok()
}

impl Ticket {
    /// The one record in Errors of the stay at finishing since `since`; the line for the log.
    fn report_late(&self, state_dir: &StateDir, conn: &mut Connection, since: i64) -> String {
        let key = self.key();
        let number = merged_number(conn, key);
        let what =
            format!("{key}: its session did not finish the delivery after PR #{number} merged");
        let mut error = Report::new(&format!("finish-late:{key}"), "error", &what);
        error.detail = Some(format!(
            "It did not say `step {key} done` within {} hours of the merge.",
            LIMIT / 3600
        ));
        prw_errors::report(state_dir, &error);
        let _ = keep::note_put(conn, KIND, key, &since.to_string());
        log::action(&what);
        what
    }
}

/// The check's turn: each ticket at finishing that nobody finishes is over. One whose session is late gets its one
/// record in Errors first, and its session ends.
pub fn run(state_dir: &StateDir, reg: &Registry, conn: &mut Connection, now: i64) -> Vec<String> {
    let mut lines = Vec::new();
    if !finishes(state_dir) {
        return lines;
    }
    for one in door::list(conn, reg, None).unwrap_or_default() {
        let Some(since) = clock::parse(&one.since)
            .filter(|_| one.tbl == "step" && one.state == "finishing" && !one.parked)
        else {
            continue;
        };
        let ticket = Ticket::of(conn, &one.key);
        let why = if !ticket.told(conn, state_dir) {
            "no session of PR Watch's is on it"
        } else if now - since >= LIMIT {
            if due(since, now, reported(conn, &one.key)) {
                lines.push(ticket.report_late(state_dir, conn, since));
            }
            for session in ticket.sessions(conn) {
                if let Err(why) = end::close(conn, state_dir, &session) {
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
        match ticket.advance((conn, reg), (StepEvent::Late, why), BY, now) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stay_is_late_after_two_hours_once_and_not_when_old() {
        assert!(!due(0, LIMIT - 1, None), "not yet");
        assert!(due(0, LIMIT, None));
        assert!(!due(0, LIMIT + 60, Some(0)), "this stay was reported");
        assert!(due(100, LIMIT + 100, Some(0)), "a later stay is a new one");
        assert!(
            !due(0, LIMIT + STALE + 1, None),
            "an old stay is left alone"
        );
    }
}
