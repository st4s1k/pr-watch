use prw_core::state::{Event, State};
use prw_core::table::Who;
use prw_pr::engine::{PASS_ENDED, PRIVATE};
use prw_pr::item::ItemEvent;
use prw_pr::items::ITEM;
use prw_pr::picture::Thread;
use prw_store::decision::{Change, Decision, Move};
use prw_store::keep::{Say, SayEvent};
use prw_types::failure::{refused, Failure};

use crate::nopush::NO_STAGE;

pub struct FixedItemSnap {
    pub id: String,
    pub version: i64,
    pub in_pushed_head: bool,
    pub outside_repo: bool,
}

pub struct ReplyChangeSnap {
    pub id: i64,
    pub thread: String,
    pub version: i64,
    pub speaks_of_change: bool,
}

pub struct NoPushSnap {
    pub key: String,
    pub job: String,
    pub folder_display: String,
    pub edited: bool,
    pub has_repo: bool,
    pub fixed: Vec<FixedItemSnap>,
    pub written: Vec<ReplyChangeSnap>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoPushAction {
    PostDue,
    DonePr { job: String },
}

pub struct NoPushRule;

impl NoPushRule {
    pub fn speaks_of_change(said_note: Option<&str>) -> bool {
        let word = said_note.unwrap_or_default();
        !(word.starts_with(Thread::UNCHANGED) || word.starts_with("your call"))
    }

    pub fn outside_paths(text: &str) -> Vec<&str> {
        text.lines()
            .filter_map(|line| line.strip_prefix("+++ "))
            .map(|path| path.split('\t').next().unwrap_or(path))
            .filter(|path| *path != "/dev/null")
            .collect()
    }

    pub fn decide(snap: &NoPushSnap) -> Result<Decision<NoPushAction>, Failure> {
        let nothing = || {
            refused(format!(
                "nothing is staged in {}: `git add` the fixes first ({NO_STAGE})",
                snap.folder_display
            ))
        };
        if !snap.job.starts_with("fix-") {
            return Err(nothing());
        }
        for item in &snap.fixed {
            if !item.in_pushed_head && !item.outside_repo {
                return Err(nothing());
            }
        }
        if snap.fixed.is_empty() && snap.written.is_empty() {
            return Err(nothing());
        }
        if snap.fixed.is_empty() && !snap.edited {
            if let Some(reply) = snap.written.iter().find(|reply| reply.speaks_of_change) {
                return Err(refused(format!(
                    "nothing is staged in {}, and your reply to {} speaks of a change: `git add` it there (or pass --folder), then run this again",
                    snap.folder_display,
                    reply.thread
                )));
            }
        }
        if !snap.has_repo {
            return Err(refused(format!("{} is not a watched repo", snap.key)));
        }
        let mut decision = Decision::default();
        let mut cleared_head = false;
        for item in &snap.fixed {
            let item_key = format!("{}/{}", snap.key, item.id);
            if item.in_pushed_head {
                decision.changes.push(Change::MoveSession(
                    Move {
                        tbl: ITEM,
                        key: item_key.clone(),
                        event: ItemEvent::Stage.word(),
                        by: Who::ANY_SESSION,
                        why: snap.job.clone(),
                        job_kind: None,
                        read: item.version,
                    },
                    snap.job.clone(),
                ));
                decision.changes.push(Change::Move(Move {
                    tbl: ITEM,
                    key: item_key,
                    event: ItemEvent::Push.word(),
                    by: Who::App,
                    why: snap.job.clone(),
                    job_kind: None,
                    read: item.version + 1,
                }));
                cleared_head = true;
            } else {
                decision.changes.push(Change::MoveSession(
                    Move {
                        tbl: ITEM,
                        key: item_key,
                        event: ItemEvent::Applied.word(),
                        by: Who::ANY_SESSION,
                        why: snap.job.clone(),
                        job_kind: None,
                        read: item.version,
                    },
                    snap.job.clone(),
                ));
            }
        }
        if cleared_head {
            decision.changes.push(Change::Clear {
                kind: PRIVATE,
                key: snap.key.clone(),
            });
            decision.changes.push(Change::Clear {
                kind: PASS_ENDED,
                key: snap.key.clone(),
            });
        }
        for reply in &snap.written {
            decision.changes.push(Change::Move(Move {
                tbl: Say::TABLE,
                key: Say::reply_key(&snap.key, reply.id),
                event: SayEvent::Due.word(),
                by: Who::App,
                why: "no push is due".into(),
                job_kind: None,
                read: reply.version,
            }));
        }
        decision.actions.push(NoPushAction::PostDue);
        decision.actions.push(NoPushAction::DonePr {
            job: snap.job.clone(),
        });
        Ok(decision)
    }
}

#[cfg(test)]
#[path = "tests/nopush.rs"]
mod tests;
