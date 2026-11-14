//! PR Watch's own session on a ticket, on Opus, idle with its steps still open: one message naming them, two at most a
//! start. Opus 5.5 may end a turn while work is owed (Anthropic, "Prompting Claude Opus 5.5", unattended runs); with
//! nobody there the session sits idle. After each check, for each live plan or build session: the ticket's step says
//! what is open. Not the plan written (it waits for Build it, yours), nor the PR's step; not while its question waits
//! for your answer, a prompt holds its window (an approval, Claude Code's question dialog), or a run it started in
//! its latest turn goes on. A second message only once it ran and stopped again after the first. The count is kept
//! per start, so a session started again counts again.

use prw_core::config::Settings;
use prw_core::door;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_sessions::keepgoing::{self, Nudges};
use prw_sessions::record::Record;

use crate::dialog;
use crate::ticket::Ticket;

/// The nudge of the sessions on Opus that sit idle with steps open, at `now`.
pub struct GoOn<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
}

/// The note of the messages (key: the ticket): `<when the session began>:<count>:<when the last was sent>`.
const NOTE: &str = "ticketgoon";

impl GoOn<'_> {
    /// Whether the session runs on Opus: the model its kind is set to, else Claude Code's own.
    fn on_opus(&self, session: &Record) -> bool {
        let row = if session.kind == Kind::Build {
            "building"
        } else {
            "planning"
        };
        keepgoing::opus(&Settings::of(self.state_dir).model_of(row).0)
    }

    /// What is open for the session on `key` now, empty when it is owed no message: its step, no question asked, no prompt
    /// in its window.
    fn items(conn: &Connection, key: &str, session: &Record) -> &'static str {
        let asked = door::read(conn, "question", key)
            .ok()
            .flatten()
            .is_some_and(|kept| kept.state == "asked");
        let Some(items) = Ticket::of(conn, key)
            .step_word()
            .as_deref()
            .and_then(keepgoing::ticket_items)
        else {
            return "";
        };
        if asked || session.event == "approval" || dialog::read(&session.claude).is_some() {
            return "";
        }
        items
    }

    /// The check's turn: one message to each session due. Failures are logged; the next check tries again.
    pub fn run(&self, conn: &mut Connection) {
        let mut keys: Vec<String> = prw_sessions::record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .map(|one| one.key)
            .filter(|key| !key.is_empty())
            .collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            let Some(session) = Ticket::of(conn, &key).sessions(conn).pop() else {
                continue;
            };
            let items = Self::items(conn, &key, &session);
            if items.is_empty() || !self.on_opus(&session) {
                continue;
            }
            let nudges = Nudges {
                note: NOTE,
                key: &key,
            };
            nudges.nudge(self.state_dir, conn, &session, items, self.now);
        }
    }
}
