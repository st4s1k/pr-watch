//! A session that did not finish the delivery: a ticket at finishing is told once to finish (finish.rs) and the
//! session has `LIMIT` to say `step <KEY> done`. After that, one record in Errors (once per stay at finishing, never
//! at each check) and the ticket's session ends; the step stays finishing until Jira's Done or a `done` ends it. A stay
//! older than `LIMIT` plus a day was before PR Watch looked, and is left alone; with Finish in Jira off, or with no plan
//! or build session on the ticket, nobody was told (`Ticket::told`), so nothing is late. No timer: the step's stamp is
//! the clock.
use std::path::Path;

use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{clock, door, keep, log};
use prw_errors::Report;
use prw_sessions::end;

use crate::finish::merged_number;
use crate::ticket::Ticket;

const KIND: &str = "finish late";
const LIMIT: i64 = 2 * 3600;
const STALE: i64 = clock::DAY;

/// Whether the stay at finishing since `since` is late at `now` and not reported yet (`reported`: the `since` of the
/// stay that was).
fn due(since: i64, now: i64, reported: Option<i64>) -> bool {
    let waited = now - since;
    (LIMIT..=LIMIT + STALE).contains(&waited) && reported != Some(since)
}

fn reported(conn: &Connection, key: &str) -> Option<i64> {
    keep::note_get(conn, KIND, key).ok().flatten()?.parse().ok()
}

/// The check's turn: each ticket whose session is late gets its one record in Errors and its session ends.
pub fn run(state_dir: &Path, reg: &Registry, conn: &mut Connection, now: i64) -> Vec<String> {
    let mut lines = Vec::new();
    for one in door::list(conn, reg, None).unwrap_or_default() {
        let Some(since) = clock::parse(&one.since)
            .filter(|_| one.tbl == "step" && one.state == "finishing" && !one.parked)
        else {
            continue;
        };
        if !due(since, now, reported(conn, &one.key))
            || !Ticket::of(conn, &one.key).told(conn, state_dir)
        {
            continue;
        }
        let number = merged_number(conn, &one.key);
        let what = format!(
            "{}: its session did not finish the delivery after PR #{number} merged",
            one.key
        );
        let mut error = Report::new(&format!("finish-late:{}", one.key), "error", &what);
        error.detail = Some(format!(
            "It did not say `step {} done` within {} hours of the merge.",
            one.key,
            LIMIT / 3600
        ));
        prw_errors::report(state_dir, &error);
        let _ = keep::note_put(conn, KIND, &one.key, &since.to_string());
        for session in Ticket::of(conn, &one.key).sessions(conn) {
            if let Err(why) = end::close(conn, state_dir, &session) {
                lines.push(format!(
                    "{}: session {} did not end: {why}",
                    one.key, session.id
                ));
            }
        }
        log::action(&what);
        lines.push(what);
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
