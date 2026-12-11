use prw_core::session::Kind;
use prw_sessions::record::Record;
use prw_store::claimed;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::claims::{Claims, Yours};
use crate::ended::Ended;
use crate::prs::Pr;
use crate::read;
use crate::reopen::Reopen;
use crate::ticket::Ticket;
use crate::who::OnTicket;

pub struct Button<'a> {
    pub conn: &'a Db,
    pub key: &'a str,
}

pub struct Offer<'a> {
    pub state_dir: &'a StateDir,
    pub row: &'a Value,
    pub step: Option<&'a str>,
    pub prs: &'a [Pr],
    pub head: bool,
    pub nested: bool,
    pub by_itself: bool,
}

impl Button<'_> {
    pub(crate) fn labeled(label: &str) -> Value {
        json!({"label": label, "act": "start", "primary": false})
    }

    pub fn no_session(&self) -> bool {
        let key = self.key;
        Record::all(self.conn).is_ok_and(|all| {
            all.iter().all(|one| {
                one.key.to_string() != key
                    || !matches!(one.kind, Kind::Plan | Kind::Build | Kind::Mine)
            })
        })
    }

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

    pub fn stopped(&self, state_dir: &StateDir) -> bool {
        let Self { conn, key } = *self;
        Ticket::of(conn, key)
            .step_word()
            .is_some_and(|step| step == "stopped")
            || Ended { state_dir }.of(conn, key).is_some()
    }

    fn claim(found: &Yours) -> Value {
        let hover = match found {
            Yours::Open(_) => "PR Watch rebases and watches its PR again. No plan starts.",
            Yours::Nothing => "PR Watch plans it again.",
            Yours::Ended => return Value::Null,
        };
        json!({"label": "Claim", "act": "unclaim", "primary": false, "title": hover})
    }

    pub fn of(&self, offer: &Offer<'_>) -> Value {
        let Self { conn, key } = *self;
        let Offer {
            state_dir,
            row,
            step,
            prs,
            head,
            nested,
            by_itself,
        } = *offer;
        if row["mine"] != true || read::done(row) {
            return Value::Null;
        }
        if key
            .parse::<prw_types::TicketKey>()
            .is_ok_and(|ticket| claimed::Claims(conn).kept(&ticket).is_some())
        {
            return if Claims::own_task(conn, key).is_none() {
                Self::claim(&Yours::of(conn, key, prs))
            } else {
                Value::Null
            };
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
