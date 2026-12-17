use std::collections::{BTreeSet, HashMap};

use prw_core::log::OrLog;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_pr::mergeafter::MergeAfter;
use prw_pr::mergeafterread::MergeAfterRead;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::testing::Testing;

pub struct MergeAfters<'a> {
    pub board: &'a dyn TicketBoard,
}

impl MergeAfters<'_> {
    fn read(&self, keys: &[TicketKey]) -> HashMap<String, Option<Value>> {
        let site = self.board.site();
        self.board
            .read_tickets(keys, TicketScope::Status)
            .into_iter()
            .filter_map(|item| {
                let ticket = item.result.ok()??;
                let status = &ticket.status;
                let key = item.key.as_str();
                let shown = (!Testing::deployed(&status.name, &status.category))
                    .then(|| json!({"status": status.name, "url": format!("{site}/browse/{key}")}));
                Some((key.to_string(), shown))
            })
            .collect()
    }

    fn keep(conn: &mut Db, key: &str, read: Option<&Option<Value>>) -> Result<(), Failure> {
        match read {
            Some(Some(shown)) => MergeAfterRead::put(conn, key, shown),
            Some(None) => {
                MergeAfter::forget_everywhere(conn, key)?;
                MergeAfterRead::forget(conn, key)
            }
            None => {
                let url = MergeAfterRead::shown(conn, key)["url"].clone();
                MergeAfterRead::put(conn, key, &json!({"status": "", "url": url}))
            }
        }
    }

    pub fn follow(&self, conn: &mut Db) {
        let held: BTreeSet<String> = MergeAfter::all(conn)
            .into_iter()
            .map(|(_, key)| key)
            .filter(|key| key.parse::<TicketKey>().is_ok())
            .collect();
        for gone in MergeAfterRead::keys(conn)
            .into_iter()
            .filter(|key| !held.contains(key))
        {
            MergeAfterRead::forget(conn, &gone).or_log("merge-afters");
        }
        let asked: Vec<TicketKey> = held.iter().filter_map(|key| key.parse().ok()).collect();
        if asked.is_empty() {
            return;
        }
        let read = self.read(&asked);
        for key in &held {
            Self::keep(conn, key, read.get(key)).or_log("merge-afters");
        }
    }
}

#[cfg(test)]
#[path = "tests/mergeafters.rs"]
mod tests;
