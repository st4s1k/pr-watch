use prw_core::jira::ticket::Ticket;
use prw_core::log::{self, OrLog};
use prw_core::ticketboard::TicketBoard;
use prw_jira::HandOver;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::AccountId;
use serde_json::{json, Value};

use crate::read;

const KEPT: &str = "tickets-testing-statuses";
const DAY: i64 = 86_400;

#[derive(Default)]
pub struct Testing(Vec<String>);

impl std::ops::Deref for Testing {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.0
    }
}

impl Testing {
    pub fn kept(conn: &Db) -> Value {
        keep::Keep::on(conn)
            .serve_get(KEPT)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn keep(conn: &Db, put: &Value) {
        keep::Keep::on(conn)
            .serve_put(KEPT, &put.to_string())
            .or_log("testing note");
    }

    pub fn fetch(
        state_dir: &StateDir,
        kept: &Value,
        board: &dyn TicketBoard,
        now: i64,
    ) -> (Self, Option<Value>) {
        let site = board.site();
        let fresh = kept["site"] == site && kept["at"].as_i64().is_some_and(|at| now - at < DAY);
        let (names, put) = if fresh {
            (kept["names"].clone(), None)
        } else {
            match board.all_statuses() {
                Ok(listed) => {
                    let names: Vec<&str> = listed
                        .iter()
                        .map(|one| one.name.as_str())
                        .filter(|name| !name.is_empty())
                        .collect();
                    let put = json!({"site": site, "at": now, "names": names});
                    (put["names"].clone(), Some(put))
                }
                Err(why) => {
                    log::action(&format!(
                        "tickets: Jira's statuses were not read, tickets with a tester may be missing: {why}"
                    ));
                    let same_site = kept["site"] == site;
                    let names = if same_site {
                        kept["names"].clone()
                    } else {
                        Value::Null
                    };
                    (names, None)
                }
            }
        };
        let extra = Self::given(state_dir);
        let mut found: Vec<String> = Vec::new();
        for name in names
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(String::from))
        {
            if extra.named(&name) && !found.iter().any(|one| one.eq_ignore_ascii_case(&name)) {
                found.push(name);
            }
        }
        (Self(found), put)
    }

    pub fn given(state_dir: &StateDir) -> Self {
        Self(HandOver::given(state_dir))
    }

    pub fn named(&self, name: &str) -> bool {
        HandOver::to_testers(name, &self.0)
    }

    pub(crate) fn yours(&self, ticket: &Ticket, me: Option<&AccountId>) -> bool {
        read::assigned_to(ticket, me) || self.named(&ticket.status.name)
    }

    pub fn deployed(name: &str, category: &str) -> bool {
        HandOver::deployed(name, category)
    }

    pub fn delivered(&self, name: &str) -> bool {
        self.named(name) || Self::deployed(name, "")
    }
}

#[cfg(test)]
#[path = "tests/testing.rs"]
mod tests;
