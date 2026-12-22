use prw_core::config::Settings;
use prw_core::log;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_sessions::end::End;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::prs::Pr;
use crate::ticket::Ticket;
use crate::wordswait::WordsWait;

pub struct Stay<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub now: i64,
}

fn settled(step: &str, finish_on: bool) -> bool {
    matches!(step, "done" | "moving_jira" | "your_call") || (step == "finishing" && !finish_on)
}

fn stayed(merged: i64, stay_minutes: i64, now: i64) -> bool {
    now >= merged + stay_minutes * 60
}

impl Stay<'_> {
    #[cfg(test)]
    pub fn run(&self, conn: &mut Db, rows: &[&Value]) -> Vec<String> {
        self.run_on(conn, &prw_pr::pictureshelf::PictureShelf::new(), rows)
    }

    pub fn run_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        rows: &[&Value],
    ) -> Vec<String> {
        let (state_dir, now) = (self.state_dir, self.now);
        let (finish_on, stay) = (
            Ticket::finishes(state_dir),
            Settings::of(state_dir).stay_open_minutes(),
        );
        let all = Pr::by_ticket_on(conn, shelf);
        let held = match WordsWait::held(conn) {
            Ok(held) => held,
            Err(why) => {
                log::action(&format!(
                    "tickets: no session ended after its merge, who still writes cannot be read: {why}"
                ));
                return Vec::new();
            }
        };
        let mut lines = Vec::new();
        for (key, ticket) in Ticket::with_steps(conn, rows) {
            let ended = all
                .get(&key)
                .and_then(|found| Pr::merged_at(conn, found))
                .is_some_and(|merged| stayed(merged, stay, now));
            if !settled(ticket.id(), finish_on) || !ended || held.contains(&key) {
                continue;
            }
            let live = match ticket.sessions(conn) {
                Ok(live) => live,
                Err(why) => {
                    log::action(&format!("{key}: no session ended after its merge: {why}"));
                    continue;
                }
            };
            for session in live {
                let line =
                    match End::of(state_dir, self.sessions, self.programs).close(conn, &session) {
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
