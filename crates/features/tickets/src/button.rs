//! A row's one button: Start on a ticket of yours that nothing is on, Resume on one you stopped or whose session ended,
//! Start too on a ticket Jira reopened after its PR merged (back at Plan: `reopen.rs`), Build it on a ready plan while Build by itself is off (it presses `build`), Give back on one you claimed (not an own task, and not one whose PRs all merged or closed), none otherwise. Start and Resume press `start` (a stopped or ended
//! ticket's Start is its Resume); Give back presses `unclaim`. A subtask under its story
//! never has Start: the story row's Start starts it (`storystart`). Nothing is on a ticket when it has no PR in any state, no
//! kept step, no session of PR Watch's, no teammate's PR and no branch on origin that names it (as the check last saw
//! them; Start looks at the branches again when it is pressed).

use prw_core::claimed;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_sessions::record::Record;
use serde_json::{json, Value};

use crate::claims::{Claims, Yours};
use crate::ended::Ended;
use crate::prs::Pr;
use crate::read;
use crate::reopen::Reopen;
use crate::ticket::Ticket;
use crate::who::OnTicket;

/// The row's button of the ticket `key`.
pub struct Button<'a> {
    pub conn: &'a Connection,
    pub key: &'a str,
}

impl Button<'_> {
    /// The row's button of this `label`: it presses `start`.
    pub(crate) fn labeled(label: &str) -> Value {
        json!({"label": label, "act": "start", "primary": false})
    }

    /// True when no plan, build or session of yours (Start in my session) has ever worked on `key`: a review of a
    /// teammate's PR that names it is no work on the ticket.
    pub fn no_session(&self) -> bool {
        let key = self.key;
        Record::all(self.conn).is_ok_and(|all| {
            all.iter().all(|one| {
                one.key != key || !matches!(one.kind, Kind::Plan | Kind::Build | Kind::Mine)
            })
        })
    }

    /// True when nothing is on `key`: no PR of yours in any state, no session of PR Watch's, no teammate's PR and no branch
    /// on origin (as the check last saw them).
    pub fn nobody(&self, has_pr: bool) -> bool {
        !has_pr
            && self.no_session()
            && OnTicket {
                conn: self.conn,
                key: self.key,
            }
            .line()
            .is_none()
    }

    /// True when the app treats `key` as stopped: you stopped it, or its session ended with no Stop of yours. The row draws
    /// Resume for it, and its map does not run.
    pub fn stopped(&self, state_dir: &StateDir) -> bool {
        let Self { conn, key } = *self;
        Ticket::of(conn, key)
            .step_word()
            .is_some_and(|step| step == "stopped")
            || Ended { state_dir }.of(conn, key).is_some()
    }

    /// Give back: it presses `unclaim`; the hover says what follows. None on a ticket whose PRs all ended: it stays Not
    /// yours until Jira shows Done.
    fn give_back(found: &Yours) -> Value {
        let hover = match found {
            Yours::Open(_) => "PR Watch rebases and watches its PR again. No plan starts.",
            Yours::Nothing => "PR Watch plans it again.",
            Yours::Ended => return Value::Null,
        };
        json!({"label": "Give back", "act": "unclaim", "primary": false, "title": hover})
    }

    /// The row's button, `null` for none. `step` is its kept step's state, `prs` the PRs of yours that name it, in any
    /// state, `head` that it is a story with subtasks (`storystart` gives it Start), `nested` that it is a subtask whose story
    /// is on the tab (it has no Start of its own, only Resume), `by_itself` that Build by itself is on.
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        &self,
        state_dir: &StateDir,
        row: &Value,
        step: Option<&str>,
        prs: &[Pr],
        head: bool,
        nested: bool,
        by_itself: bool,
    ) -> Value {
        let Self { conn, key } = *self;
        if row["mine"] != true || read::done(row) {
            return Value::Null;
        }
        if claimed::Claims(conn).kept(key).is_some() && Claims::own_task(conn, key).is_none() {
            return Self::give_back(&Yours::of(conn, key, prs));
        }
        if head {
            return Value::Null;
        }
        let startable = row["category"] == read::TODO || row["category"] == read::PROGRESS;
        match step {
            Some("plan") if (Reopen { state_dir, key }).waits(conn) => Self::labeled("Start"),
            Some(_) if self.stopped(state_dir) => Self::labeled("Resume"),
            Some("plan_ready") if !by_itself => {
                json!({"label": "Build it", "act": "build", "primary": true})
            }
            None if startable && !nested && self.nobody(!prs.is_empty()) => Self::labeled("Start"),
            _ => Value::Null,
        }
    }
}

#[cfg(test)]
#[path = "tests/button.rs"]
mod tests;
