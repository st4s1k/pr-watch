use prw_core::state::{Event, State};
use prw_core::table::Who;
use prw_pr::engine::STAGED_MESSAGE;
use prw_pr::item::ItemEvent;
use prw_pr::items::{self, ITEM};
use prw_pr::picture::Thread;
use prw_pr::pr::Pr;
use prw_pr::readat::ReadAt;
use prw_store::decision::{Change, Decision, Move};
use prw_store::keep::{Say, SayEvent};
use prw_store::pushoutcome::{PushOutcome, KIND as PUSH_OUTCOME_KIND};
use prw_types::failure::{refused, Failure};
use prw_types::CommitSha;

use crate::push::{Outcome, HOLD, LOST};
use crate::rebasedfrom::RebasedFrom;

pub struct StagedItemSnap {
    pub id: String,
    pub version: i64,
}

pub struct PushReplySnap {
    pub id: i64,
    pub thread: String,
    pub version: i64,
    pub mark: String,
}

pub struct PushSnap {
    pub job: String,
    pub staged_head: Option<CommitSha>,
    pub pushed_head: Option<CommitSha>,
    pub holder_id: Option<String>,
    pub staged_items: Vec<StagedItemSnap>,
    pub written_replies: Vec<PushReplySnap>,
    pub has_read_tree: bool,
    pub rebased_from: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum PushAction {
    MoveItem {
        id: String,
        change: Change,
    },
    MoveReply {
        id: i64,
        change: Change,
    },
    MovePicture {
        head: CommitSha,
        level: bool,
    },
    RecordPushed {
        head: CommitSha,
        ids: Vec<String>,
    },
    ClearStaged,
    ForgetReadTree,
    ForgetTold {
        session_id: String,
    },
    MovePrYourCall {
        job: String,
        because: String,
    },
    DonePr {
        job: String,
        word: &'static str,
        why: Option<String>,
    },
}

pub struct PushRule;

impl PushRule {
    pub fn check_branch(key: &str, branch: &str) -> Result<(), Failure> {
        if branch.is_empty() {
            return Err(refused(format!(
                "{key} has no branch kept: nothing to push to"
            )));
        }
        Ok(())
    }

    pub fn check_pushing(key: &str, pr_state: Option<Pr>) -> Result<(), Failure> {
        if pr_state != Some(Pr::Pushing) {
            return Err(refused(format!("{key} is not pushing: nothing is pushed")));
        }
        Ok(())
    }

    pub fn should_amend(
        git_staged: bool,
        message: Option<&str>,
        head_message: Option<&str>,
    ) -> bool {
        let reworded = match (message, head_message) {
            (Some(text), Some(head)) => head != text,
            _ => false,
        };
        git_staged || reworded
    }

    pub fn outcome_why(outcome: &Outcome) -> String {
        match outcome {
            Outcome::LeaseLost => {
                "someone pushed to the branch meanwhile; the fixes are unstaged".into()
            }
            Outcome::Pushed => String::new(),
            Outcome::Refused(words) => words.clone(),
        }
    }

    pub fn held_decision(key: &str, why: Option<&str>) -> Decision<()> {
        let change = match why {
            Some(text) => Change::NoteText {
                kind: HOLD,
                key: key.into(),
                value: text.into(),
            },
            None => Change::Clear {
                kind: HOLD,
                key: key.into(),
            },
        };
        Decision {
            changes: vec![change],
            actions: Vec::new(),
        }
    }

    pub fn decide_outcome(
        read: &ReadAt<PushSnap>,
        outcome: &Outcome,
        key: &str,
        now: i64,
    ) -> Decision<PushAction> {
        let snap = &read.value;
        let mut decision = Decision::default();
        let why = Self::outcome_why(outcome);
        let head_s = snap
            .pushed_head
            .as_ref()
            .map_or_else(String::new, ToString::to_string);
        let stored_outcome = PushOutcome {
            at: now,
            word: outcome.word().into(),
            why: why.clone(),
            head: head_s,
        };
        if let Ok(value) = serde_json::to_value(stored_outcome) {
            decision.changes.push(Change::Note {
                kind: PUSH_OUTCOME_KIND,
                key: key.into(),
                value,
            });
        }
        let level = snap.staged_head.as_ref() != Some(&read.head);
        let ids: Vec<String> = snap
            .staged_items
            .iter()
            .map(|item| item.id.clone())
            .collect();
        if let Some(head) = &snap.pushed_head {
            decision.actions.push(PushAction::MovePicture {
                head: head.clone(),
                level,
            });
            decision.actions.push(PushAction::RecordPushed {
                head: head.clone(),
                ids,
            });
            decision.changes.push(Change::NoteText {
                kind: RebasedFrom::NOTE,
                key: key.into(),
                value: RebasedFrom::with(&snap.rebased_from, read.head_str()),
            });
        }
        match outcome {
            Outcome::Refused(words) => {
                decision.actions.push(PushAction::MovePrYourCall {
                    job: snap.job.clone(),
                    because: words.clone(),
                });
                return decision;
            }
            Outcome::Pushed => Self::apply_finish(&mut decision, snap, key, true),
            Outcome::LeaseLost => {
                Self::apply_finish(&mut decision, snap, key, false);
                decision.changes.push(Change::NoteText {
                    kind: LOST,
                    key: key.into(),
                    value: read.head_str().into(),
                });
                if snap.has_read_tree {
                    decision.actions.push(PushAction::ForgetReadTree);
                }
            }
        }
        decision.actions.push(PushAction::DonePr {
            job: snap.job.clone(),
            word: outcome.word(),
            why: (!why.is_empty()).then_some(why),
        });
        decision
    }

    fn apply_finish(
        decision: &mut Decision<PushAction>,
        snap: &PushSnap,
        key: &str,
        pushed_ok: bool,
    ) {
        let item_event = if pushed_ok {
            ItemEvent::Push
        } else {
            ItemEvent::Unstage
        };
        let item_why = if pushed_ok {
            "the push landed"
        } else {
            "the push lost its lease"
        };
        for item in &snap.staged_items {
            decision.actions.push(PushAction::MoveItem {
                id: item.id.clone(),
                change: Change::Move(Move {
                    tbl: ITEM,
                    key: format!("{key}/{}", item.id),
                    event: item_event.word(),
                    by: Who::App,
                    why: item_why.into(),
                    job_kind: None,
                    read: item.version,
                }),
            });
        }
        let reply_event = if pushed_ok {
            SayEvent::Due
        } else {
            SayEvent::Drop
        };
        let reply_why = if pushed_ok {
            "the push carried it"
        } else {
            "the push lost its lease"
        };
        for reply in &snap.written_replies {
            decision.actions.push(PushAction::MoveReply {
                id: reply.id,
                change: Change::Move(Move {
                    tbl: Say::TABLE,
                    key: Say::reply_key(key, reply.id),
                    event: reply_event.word(),
                    by: Who::App,
                    why: reply_why.into(),
                    job_kind: None,
                    read: reply.version,
                }),
            });
            if !pushed_ok {
                decision.changes.push(Change::Clear {
                    kind: items::SAID,
                    key: format!("{key}/{}", reply.thread),
                });
                decision.changes.push(Change::Clear {
                    kind: Thread::SAID_FOR,
                    key: format!("{key}/{}", reply.thread),
                });
                decision.changes.push(Change::Clear {
                    kind: Thread::READ,
                    key: format!("{key}/{}", reply.mark),
                });
            }
        }
        if !pushed_ok && !snap.written_replies.is_empty() {
            if let Some(session_id) = &snap.holder_id {
                decision.actions.push(PushAction::ForgetTold {
                    session_id: session_id.clone(),
                });
            }
        }
        decision.actions.push(PushAction::ClearStaged);
        decision.changes.push(Change::Clear {
            kind: HOLD,
            key: key.into(),
        });
        if pushed_ok {
            decision.changes.push(Change::Clear {
                kind: STAGED_MESSAGE,
                key: key.into(),
            });
        }
    }
}

#[cfg(test)]
#[path = "tests/push.rs"]
mod tests;
