use prw_core::log;
use prw_core::state::State;
use prw_core::ticketboard::TicketScope;
use prw_store::door::KeyState;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::TicketKey;
use serde_json::{json, Value};
use std::collections::HashSet;

use crate::flow::TABLE;
use crate::step::Step;
use crate::testing::Testing;
use crate::ticketrun::TicketRun;
use crate::unread::Unread;

const ASKED_IN_ONE_CHECK: usize = 10;

pub(crate) struct Gone<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Registry,
    pub data: &'a Value,
    pub rows: &'a [&'a Value],
}

impl Gone<'_> {
    pub(crate) fn rows(&self, conn: &Db) -> Result<Vec<Value>, Unread> {
        let me = self.data["meId"].as_str().and_then(|id| id.parse().ok());
        let (Some(board), Some(me)) = (self.run.jira, me) else {
            return Ok(Vec::new());
        };
        let keys = self.keys(conn)?;
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let testing = Testing::given(self.run.state_dir);
        Ok(board
            .read_tickets(&keys, TicketScope::Check)
            .into_iter()
            .filter_map(|asked| match asked.result {
                Ok(found) => found.map(|ticket| {
                    json!({
                        "key": asked.key,
                        "status": ticket.status.name,
                        "category": ticket.status.category,
                        "mine": testing.yours(&ticket, Some(&me)),
                    })
                }),
                Err(why) => {
                    log::action(&format!(
                        "{}: not judged as gone: Jira did not give the ticket: {why}",
                        asked.key
                    ));
                    None
                }
            })
            .collect())
    }

    fn keys(&self, conn: &Db) -> Result<Vec<TicketKey>, Unread> {
        let listed: HashSet<&str> = self
            .rows
            .iter()
            .filter_map(|row| row["key"].as_str())
            .collect();
        Ok(KeyState::list(conn, self.reg, Some(TABLE))
            .map_err(Unread::Steps)?
            .into_iter()
            .filter(|kept| !listed.contains(kept.key.as_str()))
            .filter(|kept| {
                Step::parse(&kept.state).is_some_and(|step| Step::WORKING.contains(&step))
            })
            .filter_map(|kept| kept.key.parse().ok())
            .take(ASKED_IN_ONE_CHECK)
            .collect())
    }
}

#[cfg(test)]
#[path = "tests/gone.rs"]
pub(crate) mod tests;
