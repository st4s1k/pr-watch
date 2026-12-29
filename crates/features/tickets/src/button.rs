use prw_sessions::record::Record;
use prw_store::claimed;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::claims::Yours;
use crate::ended::Ended;
use crate::prs::TicketPrs;
use crate::read;
use crate::reopen::Reopen;
use crate::rules::storystart::StoryStartButton;
use crate::ticket::Ticket;
use crate::who::OnTicket;

#[derive(Clone, Copy, Default)]
pub struct ButtonFlags {
    pub head: bool,
    pub nested: bool,
    pub by_itself: bool,
}

pub struct Button<'a> {
    pub conn: &'a Db,
    pub key: &'a str,
}

impl Button<'_> {
    pub(crate) fn labeled(label: &str) -> Value {
        json!({"label": label, "act": "start", "primary": false})
    }

    pub(crate) fn story_start(btn: &StoryStartButton) -> Value {
        json!({"label": btn.label, "act": "start", "primary": btn.primary, "title": btn.title})
    }

    pub fn no_session(&self) -> bool {
        Record::has_ticket_session(self.conn, self.key).is_ok_and(|has| !has)
    }

    pub fn nobody(&self, prs: &TicketPrs, has_pr: bool) -> bool {
        !has_pr && self.no_session() && OnTicket { prs, key: self.key }.line(self.conn).is_none()
    }

    pub fn stopped(&self, state_dir: &StateDir, prs: &TicketPrs) -> bool {
        let Self { conn, key } = *self;
        Ticket::of(conn, key)
            .step_word()
            .is_some_and(|step| step == "stopped")
            || Ended { state_dir }.manual_of(conn, prs, key).is_some()
    }

    fn claim(found: &Yours) -> Value {
        let hover = match found {
            Yours::Open(_) => "PR Watch rebases and watches its PR again. No plan starts.",
            Yours::Nothing => "PR Watch plans it again.",
            Yours::Ended => return Value::Null,
        };
        json!({"label": "Claim", "act": "unclaim", "primary": false, "title": hover})
    }

    fn restart(&self, found: &Yours) -> Value {
        if !Ticket::of(self.conn, self.key).has_no_session(self.conn) {
            return Value::Null;
        }
        match found {
            Yours::Open(_) | Yours::Nothing => Self::labeled("Restart"),
            Yours::Ended => Value::Null,
        }
    }

    pub fn of(
        &self,
        state_dir: &StateDir,
        row: &Value,
        step: Option<&str>,
        prs: &TicketPrs,
        flags: ButtonFlags,
    ) -> Value {
        let Self { conn, key } = *self;
        if row["mine"] != true || read::done(row) {
            return Value::Null;
        }
        let note = key
            .parse()
            .ok()
            .and_then(|ticket| claimed::Claims(conn).note(&ticket).ok().flatten());
        if let Some(note) = note {
            let found = Yours::of(prs, key);
            return if note.own() {
                self.restart(&found)
            } else {
                Self::claim(&found)
            };
        }
        if flags.head {
            return Value::Null;
        }
        let startable = row["category"] == read::TODO || row["category"] == read::PROGRESS;
        match step {
            Some(_) if self.stopped(state_dir, prs) => Self::labeled("Resume"),
            Some("waiting_for_gate") => Self::labeled("Resume"),
            Some("plan") if (Reopen { state_dir, key }).waits(conn, prs) => Self::labeled("Start"),
            Some("plan_ready") if !flags.by_itself => {
                json!({"label": "Build it", "act": "build", "primary": true})
            }
            Some("done")
                if matches!(Yours::of(prs, key), Yours::Nothing)
                    && Ticket::of(conn, key).has_no_session(conn) =>
            {
                Self::labeled("Restart")
            }
            None if startable && !flags.nested && self.nobody(prs, !prs.of(key).is_empty()) => {
                Self::labeled("Start")
            }
            _ => Value::Null,
        }
    }
}

#[cfg(test)]
#[path = "tests/button.rs"]
mod tests;
