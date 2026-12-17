use prw_core::log::OrLog;
use prw_store::keep::Keep;
use prw_store::store::Db;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

use crate::step::Step;
use crate::ticket::Ticket;

const NOTE: &str = "ticket-not-mine";

pub(crate) struct NotMine;

impl NotMine {
    pub(crate) fn read(
        conn: &Db,
        rows: &[&Value],
        steps: &HashMap<String, Ticket>,
    ) -> HashSet<String> {
        let keep = Keep::on(conn);
        let mut strayed = HashSet::new();
        for row in rows {
            let Some(key) = row["key"].as_str() else {
                continue;
            };
            if row["mine"] == true {
                keep.note_del(NOTE, key).or_log("not-mine note");
                continue;
            }
            let working = steps
                .get(key)
                .and_then(Ticket::step)
                .is_some_and(|step| Step::WORKING.contains(&step));
            if !working {
                continue;
            }
            if keep.note_get(NOTE, key).ok().flatten().is_some() {
                strayed.insert(key.to_string());
            } else {
                keep.note_put(NOTE, key, "1").or_log("not-mine note");
            }
        }
        strayed
    }
}
