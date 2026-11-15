//! A ticket's session stays open after its PR opens, as the old app kept it: it ends once the PR merged and the
//! stay-open time (Settings › Open for questions, `auto_review.stay_open_minutes`) passed, as a review pass's window
//! does. Not while the session owes `step <KEY> done` (the ticket at finishing with Finish in Jira on: `ticket.rs`'s `finish_late` gives
//! up on it), and not before the merge: a session on an open PR keeps running. The merge's time is when the PR's own
//! step went to merged, as the check saw it.

use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{door, log};
use prw_pr::engine::PR;
use prw_sessions::end::End;
use serde_json::Value;

use crate::prs::{self, Pr};
use crate::ticket::finishes;
use crate::ticket::Ticket;

/// The sessions of merged tickets that stayed open long enough, at `now`.
pub struct Stay<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
}

/// The steps whose session has nothing left to do once its stay-open time passed: finishing with nobody owed (Finish
/// in Jira off) and done.
fn settled(step: &str, finish_on: bool) -> bool {
    step == "done" || (step == "finishing" && !finish_on)
}

/// True once the merge at `merged` is `stay_minutes` old or more at `now`.
fn stayed(merged: i64, stay_minutes: i64, now: i64) -> bool {
    now >= merged + stay_minutes * 60
}

impl Stay<'_> {
    /// The time the last of `prs` merged, when every PR is over and one merged; none otherwise.
    fn merged_at(conn: &Connection, prs: &[Pr]) -> Option<i64> {
        if prs.is_empty() || prs.iter().any(Pr::open) {
            return None;
        }
        prs.iter()
            .filter(|pr| pr.merged)
            .map(|pr| {
                door::read(conn, PR, &pr.key())
                    .ok()
                    .flatten()
                    .map_or(0, |kept| kept.since)
            })
            .max()
    }

    /// The check's turn: each running session of a merged ticket whose stay-open time passed ends, one line each.
    pub fn run(&self, conn: &mut Connection, rows: &[&Value]) -> Vec<String> {
        let (state_dir, now) = (self.state_dir, self.now);
        let (finish_on, stay) = (
            finishes(state_dir),
            Settings::of(state_dir).stay_open_minutes(),
        );
        let all = prs::by_ticket(conn);
        let mut lines = Vec::new();
        for (key, ticket) in Ticket::with_steps(conn, rows) {
            let ended = all
                .get(&key)
                .and_then(|found| Self::merged_at(conn, found))
                .is_some_and(|merged| stayed(merged, stay, now));
            if !settled(ticket.id(), finish_on) || !ended {
                continue;
            }
            for session in Ticket::of(conn, &key).sessions(conn) {
                let line = match End::of(state_dir).close(conn, &session) {
                    Ok(()) => format!("{key}: its PR merged: session {} ended", session.id),
                    Err(why) => format!("{key}: session {} did not end: {why}", session.id),
                };
                log::action(&line);
                lines.push(line);
            }
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/stay.rs"]
mod tests;
