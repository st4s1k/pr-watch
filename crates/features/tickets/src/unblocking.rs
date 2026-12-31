use prw_core::log::{self, OrLog};
use prw_core::notify::Notice;
use prw_store::keep;
use prw_store::store::Db;
use serde_json::Value;

use crate::prs::{Pr, TicketPrs};
use crate::read;
use crate::rules::unblock::{BlockerLink, Seen, UnblockRow, Unblocks};
use crate::testing::Testing;
use crate::ticketrun::TicketRun;

const KEPT: &str = "tickets-unblock-seen";

pub struct Unblocking<'a> {
    pub run: &'a TicketRun<'a>,
    pub data: &'a Value,
}

impl Unblocking<'_> {
    pub fn seen(conn: &Db) -> Seen {
        let text = match keep::Keep::on(conn).serve_get(KEPT) {
            Ok(Some(text)) => text,
            Ok(None) => return Seen::default(),
            Err(why) => {
                log::action(&format!("unblock marks not read: {why}"));
                return Seen::default();
            }
        };
        match serde_json::from_str(&text) {
            Ok(seen) => seen,
            Err(why) => {
                log::action(&format!("unblock marks unreadable: {why}"));
                Seen::default()
            }
        }
    }

    pub(crate) fn keep(conn: &Db, seen: &Seen) {
        match serde_json::to_string(seen) {
            Ok(text) => keep::Keep::on(conn)
                .serve_put(KEPT, &text)
                .or_log("unblock marks"),
            Err(why) => log::action(&format!("unblock marks not written: {why}")),
        }
    }

    pub(crate) fn rows_of<'a>(
        data: &'a Value,
        testing: &Testing,
        prs: &TicketPrs,
    ) -> Vec<UnblockRow<'a>> {
        read::all(data)
            .into_iter()
            .filter_map(|row| {
                let links = row["blockerLinks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|link| {
                        let key = link["key"].as_str()?;
                        let status = link["status"].as_str().unwrap_or("");
                        let here = prs.of(key);
                        Some(BlockerLink {
                            key,
                            cleared: link["done"] == true || testing.delivered(status),
                            pr_merged: here.iter().any(|pr| pr.merged)
                                && !here.iter().any(Pr::open),
                        })
                    })
                    .collect();
                Some(UnblockRow {
                    key: row["key"].as_str()?,
                    parent: prw_store::claimed::story_in(row),
                    done: read::done(row),
                    held: read::held_in_jira(row),
                    links,
                })
            })
            .collect()
    }

    pub fn follow_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let testing = Testing::given(self.run.state_dir);
        let prs = TicketPrs::read_on(conn, shelf);
        let rows = Self::rows_of(self.data, &testing, &prs);
        let before = Self::seen(conn);
        let step = Unblocks { rows: &rows }.step(&before);
        if step.seen != before {
            Self::keep(conn, &step.seen);
        }
        let mut lines = Vec::new();
        for told in step.told {
            let mine = read::yours(&read::all(self.data), &told.key);
            if !mine {
                continue;
            }
            let url = read::all(self.data)
                .iter()
                .find(|row| row["key"] == told.key.as_str())
                .and_then(|row| row["url"].as_str())
                .unwrap_or("")
                .to_string();
            self.run.notifier.send(
                "PR Watch",
                &Notice {
                    message: format!("{} is unblocked: {}", told.key, told.why),
                    url,
                    ..Default::default()
                },
            );
            let line = format!("{}: unblocked, {}", told.key, told.why);
            log::action(&line);
            lines.push(line);
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/unblocking.rs"]
mod tests;
