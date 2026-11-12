//! The end of a ticket's work: after the last PR merged, the build session finishes the delivery (the pr-implement
//! skill's "After the merge": the PR's description made true, the QA note in the story's status comment) and says
//! `step <KEY> done`. Settings › Tickets › Finish in Jira (`tickets.finish_in_jira`, on by default) lets it; off, no
//! session is told and Jira's own Done ends the step. Jira's move after the merge is moves.rs's, not the session's.

use prw_core::statedir::StateDir;
use prw_core::store::Connection;

use crate::prs;
use crate::ticket::Ticket;
use crate::work::{self, last_session};

pub fn finishes(state_dir: &StateDir) -> bool {
    state_dir.settings().setting("tickets")["finish_in_jira"]
        .as_bool()
        .unwrap_or(true)
}

impl Ticket {
    /// Whether a session is told to finish this ticket: Finish in Jira is on and the ticket has a plan or build
    /// session. `tell` and the late rule (late.rs) both ask here, so nobody is late who was never told.
    pub fn told(&self, conn: &Connection, state_dir: &StateDir) -> bool {
        finishes(state_dir) && last_session(conn, self.key()).is_some()
    }
}

/// The number of the ticket's last merged PR, "" when none.
pub fn merged_number(conn: &Connection, key: &str) -> String {
    prs::by_ticket(conn)
        .get(key)
        .and_then(|found| {
            found
                .iter()
                .rev()
                .find(|pr| pr.merged)
                .map(|pr| pr.number.clone())
        })
        .unwrap_or_default()
}

/// What the session is told when its last PR merged.
fn merged_word(key: &str, number: &str) -> String {
    format!(
        "PR Watch: {key}'s PR #{number} merged. Finish the delivery now by the prw:prw-pr-implement skill's \"After the \
         merge\"; then `step {key} done`."
    )
}

/// The ticket's session told to finish, once: the move to finishing is once. A session that still runs hears it; one
/// that ended is taken up again with its memory. A ticket with no session of PR Watch's starts none here (Start
/// does), and with Finish in Jira off none is told.
pub fn tell(conn: &mut Connection, state_dir: &StateDir, key: &str) -> Option<String> {
    if !Ticket::of(conn, key).told(conn, state_dir) {
        return None;
    }
    let word = merged_word(key, &merged_number(conn, key));
    Some(match work::tell(state_dir, conn, key, &word) {
        Ok(id) => format!("{key}: finishing: session {id} told"),
        Err(why) => format!("{key}: the session was not told: {why}"),
    })
}
