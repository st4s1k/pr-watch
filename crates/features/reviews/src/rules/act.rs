use prw_pr::readat::ReadAt;
use prw_store::decision::{Change, Decision};

use crate::lockbody::StopCause;

pub const NOT_STARTED: &str = "notstarted";

pub struct QueueBlocks {
    pub first_look_holds: bool,
    pub stops_waits: bool,
}

pub struct QueueSnap {
    pub pass_state: Option<String>,
    pub blocks: QueueBlocks,
    pub out_of_date: bool,
    pub has_news: bool,
    pub ended_head: Option<String>,
    pub by_itself: bool,
    pub too_big: Option<String>,
}

pub struct ReviewableSnap {
    pub is_open: bool,
    pub mine: bool,
    pub draft: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueStep {
    Skip,
    ForgetAndClear,
    TooBig,
    Queue,
}

pub struct ActRule;

impl ActRule {
    pub fn reviewable_for(pr: &ReviewableSnap, is_held: bool, include_mine: bool) -> bool {
        if !pr.is_open {
            return false;
        }
        if pr.mine {
            include_mine
        } else {
            !pr.draft && !is_held
        }
    }

    pub fn out_of_date(text_or_sources: bool, staged_unread: bool, debate_unread: bool) -> bool {
        text_or_sources || staged_unread || debate_unread
    }

    pub fn dead_session_cause(never_began: bool) -> StopCause {
        if never_began {
            StopCause::AppError
        } else {
            StopCause::Interrupted
        }
    }

    pub fn decide_queue_if_needed(
        read: &ReadAt<QueueSnap>,
        key: &str,
    ) -> (Decision<()>, QueueStep) {
        let snap = &read.value;
        if matches!(
            snap.pass_state.as_deref(),
            Some("queued" | "running" | "paused" | "ending")
        ) || snap.blocks.first_look_holds
            || snap.blocks.stops_waits
        {
            return (Decision::default(), QueueStep::Skip);
        }
        if !snap.out_of_date
            && !snap.has_news
            && snap.ended_head.as_deref() == Some(read.head_str())
        {
            return (Decision::default(), QueueStep::Skip);
        }
        if !snap.by_itself {
            return (Decision::default(), QueueStep::ForgetAndClear);
        }
        if let Some(why) = &snap.too_big {
            return (
                Decision {
                    changes: vec![Change::NoteText {
                        kind: NOT_STARTED,
                        key: key.into(),
                        value: why.clone(),
                    }],
                    actions: Vec::new(),
                },
                QueueStep::TooBig,
            );
        }
        (
            Decision {
                changes: vec![Change::Clear {
                    kind: NOT_STARTED,
                    key: key.into(),
                }],
                actions: Vec::new(),
            },
            QueueStep::Queue,
        )
    }
}

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
