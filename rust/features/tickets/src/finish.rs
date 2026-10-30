//! The end of a ticket's work: after the last PR merged, the build session finishes the delivery (the pr-implement
//! skill's "After the merge": the PR's description made true, the QA note in the story's status comment) and says
//! `step <KEY> done`. Settings › Tickets › Finish in Jira (`tickets.finish_in_jira`, on by default) lets it; off, no
//! session is told and Jira's own Done ends the step. Jira's move after the merge is moves.rs's, not the session's.
use std::path::Path;

use prw_core::settings;
use prw_core::store::Connection;
use prw_sessions::launch;

use crate::flow::live_sessions_of;
use crate::prs;
use crate::work::last_session;

pub fn finishes(state_dir: &Path) -> bool {
    settings::setting(state_dir, "tickets")["finish_in_jira"]
        .as_bool()
        .unwrap_or(true)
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
        "PR Watch: {key}'s PR #{number} merged. Finish the delivery now by the pr-implement skill's \"After the \
         merge\"; then `step {key} done`."
    )
}

/// The ticket's session, taken up again with its memory and the word to finish, once: the move to finishing is once.
/// A ticket with no session of PR Watch's starts none here (Start does), and with Finish in Jira off none is told.
pub fn tell(conn: &Connection, state_dir: &Path, key: &str) -> Option<String> {
    if !finishes(state_dir) || !live_sessions_of(conn, key).is_empty() {
        return None;
    }
    let session = last_session(conn, key).filter(|one| one.state == "ended")?;
    let number = merged_number(conn, key);
    Some(
        match launch::resume_with(state_dir, &session.id, &merged_word(key, &number)) {
            Ok(()) => format!("{key}: finishing: session {} told", session.id),
            Err(why) => format!("{key}: session {} did not resume: {why}", session.id),
        },
    )
}
